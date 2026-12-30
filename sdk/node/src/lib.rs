use napi_derive::napi;

#[napi]
pub struct Client(sdk_core::Client);

#[napi]
impl Client {
    #[napi(constructor)]
    pub fn new(socket_path: String) -> napi::Result<Self> {
        Ok(Self(sdk_core::Client::start(socket_path.into())?))
    }

    #[napi]
    pub fn request_start(&self, host: String, port: u16) -> i64 {
        self.0.request_start(&host, port, None) as i64
    }

    #[napi]
    pub fn request_end(&self, id: i64) {
        self.0.request_end(id as u64);
    }

    #[napi]
    pub fn dropped(&self) -> i64 {
        self.0.dropped() as i64
    }
}
