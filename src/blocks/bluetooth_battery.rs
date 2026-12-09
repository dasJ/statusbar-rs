//! Lists bluetooth devices with batteries and their state

use futures_util::StreamExt as _;
use std::collections::HashMap;
use std::sync::{mpsc::Sender, Arc, RwLock};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Proxy, Structure, Variant};

pub struct BluetoothBattery {
    dbus_conn: Arc<Connection>,
    devices: Arc<RwLock<HashMap<OwnedObjectPath, Device>>>,
}

#[derive(Debug)]
struct Device {
    percentage: u8,
    icon: Option<String>,
}

impl BluetoothBattery {
    #[allow(clippy::too_many_lines)]
    pub fn new(timer_cancel: &Sender<()>) -> Option<Self> {
        // Connect
        let Ok(dbus_conn) = zbus::block_on(Connection::system()) else {
            return None;
        };
        let dbus_conn = Arc::new(dbus_conn);

        // Build proxy
        let Ok(object_manager) = zbus::block_on(Proxy::new(
            &dbus_conn,
            "org.bluez",
            "/",
            "org.freedesktop.DBus.ObjectManager",
        )) else {
            return None;
        };

        let devices = Arc::new(RwLock::new(HashMap::<OwnedObjectPath, Device>::new()));

        // Handler for added devices
        let stream = zbus::block_on(object_manager.receive_signal("InterfacesAdded")).ok()?;
        let conn = Arc::clone(&dbus_conn);
        let devs = Arc::clone(&devices);
        let sender = timer_cancel.clone();
        std::thread::spawn(move || {
            let () = zbus::block_on(async move {
                let mut stream = stream;
                while let Some(item) = stream.next().await {
                    // Deconstruct the body of the signal
                    // This also gets us the battery percentage and skips devices without battery
                    let body = item.body();
                    let body: Structure = match body.deserialize() {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let Variant::ObjectPath(path) = body.fields()[0]
                        .try_clone()
                        .expect("Object paths cannot be FDs")
                    else {
                        continue;
                    };
                    let Variant::Dict(ref rest) = body.fields()[1] else {
                        continue;
                    };
                    let batt_str = String::from("org.bluez.Battery1");
                    let Ok(Some(Variant::Dict(batt))) = rest.get(&batt_str) else {
                        continue;
                    };
                    let Ok(Some(Variant::U8(percentage))) = batt.get(&String::from("Percentage"))
                    else {
                        continue;
                    };

                    // Ask for the icon
                    let Ok(proxy) =
                        Proxy::new(&conn, "org.bluez", &path, "org.bluez.Device1").await
                    else {
                        continue;
                    };
                    let icon = proxy.get_property::<String>("Icon").await.ok();

                    // Insert the device
                    let dev = Device { percentage, icon };
                    devs.write().unwrap().insert(path.into_owned().into(), dev);
                    let _idc = sender.send(());
                }
            });
        });

        // Handler for removed devices
        let stream = zbus::block_on(object_manager.receive_signal("InterfacesRemoved")).ok()?;
        let devs = Arc::clone(&devices);
        let sender = timer_cancel.clone();
        std::thread::spawn(move || {
            let () = zbus::block_on(async move {
                let mut stream = stream;
                while let Some(item) = stream.next().await {
                    let body = item.body();
                    let body: Structure = match body.deserialize() {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let Variant::ObjectPath(ref path) = body.fields()[0] else {
                        continue;
                    };
                    devs.write()
                        .unwrap()
                        .remove::<OwnedObjectPath>(&path.clone().into());
                    let _idc = sender.send(());
                }
            });
        });

        // Query initial state
        let objects: HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedVariant>>> =
            zbus::block_on(object_manager.call("GetManagedObjects", &())).ok()?;
        for (path, obj) in objects {
            let Some(bat) = obj.get("org.bluez.Battery1") else {
                continue;
            };
            let Some(percentage) = bat.get("Percentage") else {
                continue;
            };
            let Variant::U8(percentage) = &**percentage else {
                continue;
            };

            // Ask for the icon
            let Ok(proxy) = zbus::block_on(Proxy::new(
                &dbus_conn,
                "org.bluez",
                &path,
                "org.bluez.Device1",
            )) else {
                continue;
            };
            let icon = zbus::block_on(proxy.get_property::<String>("Icon")).ok();

            // Insert the device
            let dev = Device {
                percentage: *percentage,
                icon,
            };
            devices.write().unwrap().insert(path.clone(), dev);
        }

        Some(Self { dbus_conn, devices })
    }

    /// Updates all percentages
    pub fn update(&self) {
        let dbus_conn = Arc::clone(&self.dbus_conn);
        let devices = Arc::clone(&self.devices);
        std::thread::spawn(move || {
            let () = zbus::block_on(async move {
                let paths: Vec<_> = devices.read().unwrap().keys().cloned().collect();
                for path in paths {
                    let Ok(proxy) =
                        Proxy::new(&dbus_conn, "org.bluez", &path, "org.bluez.Battery1").await
                    else {
                        continue;
                    };
                    let percentage = proxy
                        .get_property::<u8>("Percentage")
                        .await
                        .unwrap_or_default();
                    if let Some(dev) = devices.write().unwrap().get_mut(&path) {
                        dev.percentage = percentage;
                    }
                }
            });
        });
    }

    /// Returns all icons and percentages
    pub fn percentages(&self) -> Vec<(Option<String>, u8)> {
        self.devices
            .read()
            .unwrap()
            .values()
            .map(|dev| (dev.icon.clone(), dev.percentage))
            .collect()
    }
}
