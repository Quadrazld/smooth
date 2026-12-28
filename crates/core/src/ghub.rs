//! What Logitech G HUB tells about a mouse, over the web socket it has open for its own window. Nothing about it is promised, so all of it may be missing.
use crate::battery::Power;
pub use serde_json::Value;

pub const PORT: u16 = 9010;
/// The start of the conversation. The key is no secret, only a sign that a web socket is meant.
pub const HELLO: &str = "GET / HTTP/1.1\r\nHost: localhost:9010\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: c21vb3RoLWJhdHRlcnkhIQ==\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: json\r\n\r\n";
pub const DEVICES: &str = "/devices/list";
/// No answer is that long.
const MOST: usize = 4 << 20;

/// Where the state of the battery of a device is.
pub fn battery_of(id: &str) -> String {
    format!("/battery/{id}/state")
}
/// A question, ready to be sent. Only `GET` is ever used.
pub fn question(path: &str) -> Vec<u8> {
    let text = serde_json::json!({ "msgId": "", "verb": "GET", "path": path }).to_string();
    // Whole, text, and masked, as everything from this side has to be; with zeros the mask changes nothing.
    let mut out = vec![0x81];
    match text.len() {
        n @ 0..126 => out.push(0x80 | n as u8),
        n => {
            out.push(0x80 | 126);
            out.extend((n as u16).to_be_bytes());
        }
    }
    out.extend([0; 4]);
    out.extend(text.as_bytes());
    out
}
#[derive(Debug, PartialEq)]
pub enum Frame {
    /// The rest has not arrived yet.
    More,
    /// What it says, and how long it was. Empty if it is about the connection only.
    Text(String, usize),
    /// The end, or nothing that anybody understands.
    Bad,
}
/// The first message in what has arrived.
pub fn frame(b: &[u8]) -> Frame {
    let [first, second, ..] = *b else { return Frame::More };
    if second & 0x80 != 0 {
        return Frame::Bad;
    }
    let (start, len) = match second {
        126 => match b.get(2..4) {
            Some(n) => (4, u16::from_be_bytes([n[0], n[1]]) as usize),
            None => return Frame::More,
        },
        127 => match b.get(2..10) {
            Some(n) => (10, usize::try_from(u64::from_be_bytes(n.try_into().unwrap())).unwrap_or(usize::MAX)),
            None => return Frame::More,
        },
        n => (2, n as usize),
    };
    if len > MOST {
        return Frame::Bad;
    }
    let Some(said) = b.get(start..start + len) else { return Frame::More };
    match first {
        0x81 => std::str::from_utf8(said).map_or(Frame::Bad, |s| Frame::Text(s.into(), start + len)),
        0x89 | 0x8a => Frame::Text(String::new(), start + len),
        _ => Frame::Bad,
    }
}
/// What the answer to a question contains. It also tells of other things unasked, which are not this.
pub fn answer(text: &str, path: &str) -> Option<Value> {
    let mut v: Value = serde_json::from_str(text).ok()?;
    (v.get("path")?.as_str()? == path && v.get("verb")?.as_str()? == "GET").then(|| v.get_mut("payload").map(Value::take)).flatten()
}
/// The name it has for the device with one of these product numbers, if that is there now.
pub fn device(list: &Value, products: &[u16]) -> Option<String> {
    let all = list.get("deviceInfos")?.as_array()?;
    let d = all.iter().find(|d| products.iter().any(|p| d.get("pid").and_then(Value::as_u64) == Some(*p as u64)) && d.get("state").and_then(Value::as_str) == Some("ACTIVE"))?;
    // It becomes part of a path.
    d.get("id")?.as_str().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric())).map(Into::into)
}
pub fn power(state: &Value) -> Option<Power> {
    let percent = state.get("percentage")?.as_f64().filter(|p| (0.0..=100.0).contains(p))?;
    let is = |k: &str| state.get(k).and_then(Value::as_bool).unwrap_or(false);
    Some(Power { percent: percent.round() as u8, exact: true, charging: is("charging") || is("fullyCharged") })
}

#[cfg(test)]
mod tests {
    use super::*;

    // From G HUB, with a G PRO Wireless on its cable; shortened.
    const LIST: &str = r#"{"msgId":"a","verb":"GET","path":"/devices/list","origin":"backend","result":{"code":"SUCCESS","what":""},"payload":{"deviceInfos":[{"id":"dev00000001","pid":49721,"state":"ACTIVE"},{"id":"dev00000000","pid":49288,"deviceType":"MOUSE","state":"ACTIVE","extendedDisplayName":"Pro Wireless Mouse"}]}}"#;
    const STATE: &str = r#"{"msgId":"b","verb":"GET","path":"/battery/dev00000000/state","origin":"backend","result":{"code":"SUCCESS","what":""},"payload":{"deviceId":"dev00000000","percentage":88,"mileage":36.648365,"charging":true,"criticalLevel":false,"fullyCharged":false}}"#;

    #[test]
    fn reads_the_mouse() {
        let list = answer(LIST, DEVICES).unwrap();
        let id = device(&list, &[0x4079, 0xc088]).unwrap();
        let path = battery_of(&id);
        assert_eq!(path, "/battery/dev00000000/state");
        assert_eq!(power(&answer(STATE, &path).unwrap()), Some(Power { percent: 88, exact: true, charging: true }));
        assert_eq!((answer(STATE, DEVICES), device(&list, &[0xc539])), (None, None));
        assert_eq!(answer(&STATE.replace("GET", "BROADCAST"), &path), None);
        // Not there, or with a name that would lead elsewhere.
        for (a, b) in [("ACTIVE", "ABSENT"), ("dev00000000", "../x")] {
            assert_eq!(device(&answer(&LIST.replace(a, b), DEVICES).unwrap(), &[0xc088]), None);
        }
        // Without the cable it has another number.
        let air = answer(&LIST.replace("49288", "16505"), DEVICES).unwrap();
        assert_eq!(device(&air, &[0x4079, 0xc088]).as_deref(), Some("dev00000000"));
        let with = |s: &str| power(&serde_json::from_str(s).unwrap());
        assert_eq!([with("{}"), with(r#"{"percentage":101}"#), with(r#"{"percentage":"88"}"#), with(r#"{"percentage":-1}"#), with("[]")], [None; 5]);
    }
    #[test]
    fn questions_and_frames() {
        let q = question(DEVICES);
        assert_eq!((q[0], q[1] as usize, &q[2..6]), (0x81, 0x80 | (q.len() - 6), &[0u8; 4][..]));
        assert!(std::str::from_utf8(&q[6..]).unwrap().contains(r#""verb":"GET""#));
        assert_eq!(question(&"x".repeat(200))[1], 0x80 | 126);
        let mut long = vec![0x81, 126, 1, 0];
        long.extend([b'a'; 256]);
        assert_eq!(frame(&long), Frame::Text("a".repeat(256), 260));
        assert_eq!(frame(&long[..259]), Frame::More);
        assert_eq!([frame(&[]), frame(&[0x81]), frame(&[0x81, 126, 1]), frame(&[0x81, 127, 0])], [Frame::More, Frame::More, Frame::More, Frame::More]);
        assert_eq!(frame(&[0x89, 0, 1]), Frame::Text(String::new(), 2));
        assert_eq!(
            [frame(&[0x88, 0]), frame(&[0x01, 0]), frame(&[0x81, 0x80]), frame(&[0x81, 1, 0xff]), frame(&[0x81, 127, 255, 255, 255, 255, 255, 255, 255, 255])],
            [Frame::Bad, Frame::Bad, Frame::Bad, Frame::Bad, Frame::Bad]
        );
    }
}
