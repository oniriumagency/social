//! Canal entre el administrador y el portero con bytes crudos: nunca entra en pánico, y lo
//! que acepta tiene una sola forma en bytes.
#![no_main]

use libfuzzer_sys::fuzz_target;
use social_link::{Command, Event, Message, read};

fn check<M: Message>(data: &[u8]) {
    let mut input = data;
    while let Ok(Some(message)) = read::<M>(&mut input) {
        drop(message);
    }
    if let Ok(message) = M::decode(data) {
        assert_eq!(message.encode(), data);
    }
}

fuzz_target!(|data: &[u8]| {
    check::<Command>(data);
    check::<Event>(data);
});
