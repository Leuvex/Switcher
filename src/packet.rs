#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Backspace,
    Enter,
    Tab,
    Unicode(u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub code: Code,
    pub down: bool,
}
pub fn plan(delete: usize, text: &str) -> Vec<Event> {
    let mut events = Vec::new();
    let mut pair = |code| {
        events.push(Event { code, down: true });
        events.push(Event { code, down: false })
    };
    for _ in 0..delete {
        pair(Code::Backspace)
    }
    for unit in text.encode_utf16() {
        pair(match unit {
            10 => Code::Enter,
            9 => Code::Tab,
            _ => Code::Unicode(unit),
        })
    }
    events
}
