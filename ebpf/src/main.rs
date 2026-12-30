#![no_std]
#![no_main]

// Put code that is shared with user space in this crate.
#[rustfmt::skip]
use common::{ProcEvent, ProcKind, SignalEvent};

use aya_ebpf::{
    EbpfContext,
    helpers::{
        bpf_get_current_comm, bpf_get_current_pid_tgid, bpf_ktime_get_ns,
        bpf_probe_read_kernel_str_bytes,
    },
    macros::{map, tracepoint},
    maps::{HashMap, RingBuf},
    programs::TracePointContext,
};

#[map]
static EVENTS: RingBuf = RingBuf::with_byte_size(256 * 1024, 0);

#[map]
static PROTECTED: HashMap<[u8; 16], u8> = HashMap::with_max_entries(1024, 0);

#[tracepoint]
pub fn entrypoint(ctx: TracePointContext) -> u32 {
    match try_start_agent(ctx) {
        Ok(ret) => ret,
        Err(ret) => ret,
    }
}

fn try_start_agent(ctx: TracePointContext) -> Result<u32, u32> {
    let sig: i32 = unsafe { ctx.read_at(8) }.map_err(|_| 1u32)?;
    let target_comm: [u8; 16] = unsafe { ctx.read_at(20) }.map_err(|_| 1u32)?;
    let target_pid: i32 = unsafe { ctx.read_at(36) }.map_err(|_| 1u32)?;

    let alert: u32 = if sig == 9 && unsafe { PROTECTED.get(&target_comm) }.is_some() {
        1
    } else {
        0
    };

    if let Some(mut entry) = EVENTS.reserve::<SignalEvent>(0) {
        entry.write(SignalEvent {
            sender_pid: (bpf_get_current_pid_tgid() >> 32) as u32,
            target_pid: target_pid as u32,
            sig,
            sender_comm: bpf_get_current_comm().unwrap_or([0; 16]),
            target_comm,
            alert,
        });
        entry.submit(0);
    }
    Ok(0)
}

#[map]
static PROC_EVENTS: RingBuf = RingBuf::with_byte_size(256 * 1024, 0);

const CLONE_THREAD: u64 = 0x10000;

#[inline(always)]
fn emit_proc(kind: ProcKind, pid: u32, ppid: u32, comm: [u8; 16], filename_src: *const u8) {
    if let Some(mut entry) = PROC_EVENTS.reserve::<ProcEvent>(0) {
        let ev = entry.as_mut_ptr();
        unsafe {
            (*ev).ts_ns = bpf_ktime_get_ns();
            (*ev).kind = kind as u32;
            (*ev).pid = pid;
            (*ev).ppid = ppid;
            (*ev)._pad = 0;
            (*ev).comm = comm;
            (*ev).filename = [0; 128];
            if !filename_src.is_null() {
                let _ = bpf_probe_read_kernel_str_bytes(filename_src, &mut (*ev).filename);
            }
        }
        entry.submit(0);
    }
}

#[tracepoint]
pub fn proc_fork(ctx: TracePointContext) -> u32 {
    try_proc_fork(ctx).unwrap_or(1)
}

fn try_proc_fork(ctx: TracePointContext) -> Result<u32, i32> {
    let child_pid: i32 = unsafe { ctx.read_at(8) }?;
    let flags: u64 = unsafe { ctx.read_at(32) }?;
    if flags & CLONE_THREAD != 0 {
        return Ok(0);
    }
    let parent = (bpf_get_current_pid_tgid() >> 32) as u32;
    let comm = bpf_get_current_comm().unwrap_or([0; 16]);
    emit_proc(
        ProcKind::Fork,
        child_pid as u32,
        parent,
        comm,
        core::ptr::null(),
    );
    Ok(0)
}

#[tracepoint]
pub fn proc_exec(ctx: TracePointContext) -> u32 {
    try_proc_exec(ctx).unwrap_or(1)
}

fn try_proc_exec(ctx: TracePointContext) -> Result<u32, i32> {
    let loc: u32 = unsafe { ctx.read_at(8) }?;
    let pid: i32 = unsafe { ctx.read_at(12) }?;
    let src = unsafe { (ctx.as_ptr() as *const u8).add((loc & 0xFFFF) as usize) };
    let comm = bpf_get_current_comm().unwrap_or([0; 16]);
    emit_proc(ProcKind::Exec, pid as u32, 0, comm, src);
    Ok(0)
}

#[tracepoint]
pub fn proc_exit(ctx: TracePointContext) -> u32 {
    try_proc_exit(ctx).unwrap_or(1)
}

fn try_proc_exit(ctx: TracePointContext) -> Result<u32, i32> {
    let group_dead: u8 = unsafe { ctx.read_at(32) }?;
    if group_dead == 0 {
        return Ok(0);
    }
    let comm: [u8; 16] = unsafe { ctx.read_at(8) }?;
    let pid = (bpf_get_current_pid_tgid() >> 32) as u32;
    emit_proc(ProcKind::Exit, pid, 0, comm, core::ptr::null());
    Ok(0)
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(link_section = "license")]
#[unsafe(no_mangle)]
static LICENSE: [u8; 13] = *b"Dual MIT/GPL\0";
