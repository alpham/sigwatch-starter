#![no_std]

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SignalEvent {
    pub sender_pid: u32,
    pub target_pid: u32,
    pub sig: i32,
    pub alert: u32,
    pub sender_comm: [u8; 16],
    pub target_comm: [u8; 16],
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcKind {
    Fork = 1,
    Exec = 2,
    Exit = 3,
}

impl TryFrom<u32> for ProcKind {
    type Error = u32;

    fn try_from(v: u32) -> Result<Self, u32> {
        match v {
            1 => Ok(Self::Fork),
            2 => Ok(Self::Exec),
            3 => Ok(Self::Exit),
            other => Err(other),
        }
    }
}

impl ProcKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fork => "fork",
            Self::Exec => "exec",
            Self::Exit => "exit",
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ProcEvent {
    pub ts_ns: u64,
    pub kind: u32,
    pub pid: u32,
    pub ppid: u32,
    pub _pad: u32,
    pub comm: [u8; 16],
    pub filename: [u8; 128],
}
