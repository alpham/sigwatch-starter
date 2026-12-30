use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SdkMsg {
    RequestStart {
        request_id: String,
        ts_ns: u64,
        tid: u32,
        client: String,
        session: Option<String>,
    },
    RequestEnd {
        request_id: String,
        ts_ns: u64,
    },
}
