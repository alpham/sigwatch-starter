use std::path::PathBuf;

use pyo3::prelude::*;

#[pyclass(frozen)]
struct Client(sdk_core::Client);

#[pymethods]
impl Client {
    #[new]
    fn new(socket_path: PathBuf) -> PyResult<Self> {
        Ok(Self(sdk_core::Client::start(socket_path)?))
    }

    #[pyo3(signature = (host, port, session=None))]
    fn request_start(&self, host: &str, port: u16, session: Option<String>) -> u64 {
        self.0.request_start(host, port, session)
    }

    fn request_end(&self, id: u64) {
        self.0.request_end(id);
    }

    fn dropped(&self) -> u64 {
        self.0.dropped()
    }
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Client>()
}

