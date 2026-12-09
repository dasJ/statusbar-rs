use super::{Block, I3Block, I3Event};
use jiff::ZonedDateTime;

#[derive(Default)]
pub struct DateBlock {}

impl Block for DateBlock {
    fn render(&self) -> Option<I3Block> {
        let now = ZonedDateTime::now();
        Some(I3Block {
            full_text: now.strftime("(KW%V) %a, %d.%m. (%b) %H:%M").to_string(),
            short_text: Some(now.strftime("%H:%M").to_string()),
            ..Default::default()
        })
    }

    fn click(&self, _: &I3Event) {}
}
