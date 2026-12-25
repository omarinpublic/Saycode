//! SayCode patch (PATCHES.md #11): lets node talk to the programs it starts inside the Windows fence.
//!
//! node gives a program it starts two ends of a named pipe. It creates the pipe without saying who may use it, and
//! Windows then lets only the user, SYSTEM and administrators write. Inside the fence every write also needs one of
//! the fence's own identities, so node was refused by the pipe it had just made: `spawn EPERM` for esbuild,
//! `node --test`, npm scripts and every worker.
//!
//! This small library is loaded by node programs inside the fence only (NODE_OPTIONS, see src/saycode_fence.rs). For
//! pipes made without permissions of their own it names the same user and, in addition, this Windows sign-in session,
//! which the fence already accepts for unnamed pipes and other objects of the same program. It opens no file and no
//! network, and changes nothing outside the process that loads it.
//!
//! build.rs compiles this file with rustc alone: no dependencies, no workspace member, no Cargo.lock change.

#![cfg(windows)]
#![allow(dead_code, non_snake_case)]

use std::ffi::c_char;
use std::ffi::c_void;
use std::mem::offset_of;
use std::mem::size_of;
use std::ptr::null;
use std::ptr::null_mut;
use std::sync::Once;
use std::sync::OnceLock;

type Handle = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SidAndAttributes {
    sid: *mut c_void,
    attributes: u32,
}

#[repr(C)]
struct TokenGroups {
    count: u32,
    first: SidAndAttributes,
}

#[link(name = "kernel32")]
extern "system" {
    fn CloseHandle(handle: Handle) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut Handle) -> i32;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *const c_void;
    fn VirtualProtect(address: *mut c_void, size: usize, protection: u32, old: *mut u32) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn AddAccessAllowedAce(acl: *mut c_void, revision: u32, mask: u32, sid: *mut c_void) -> i32;
    fn GetLengthSid(sid: *mut c_void) -> u32;
    fn GetTokenInformation(
        token: Handle,
        class: i32,
        buffer: *mut c_void,
        size: u32,
        needed: *mut u32,
    ) -> i32;
    fn InitializeAcl(acl: *mut c_void, size: u32, revision: u32) -> i32;
    fn InitializeSecurityDescriptor(descriptor: *mut c_void, revision: u32) -> i32;
    fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
    fn SetSecurityDescriptorDacl(
        descriptor: *mut c_void,
        present: i32,
        acl: *mut c_void,
        defaulted: i32,
    ) -> i32;
}

const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_USER_CLASS: i32 = 1;
const TOKEN_GROUPS_CLASS: i32 = 2;
const LOGON_SESSION: u32 = 0xC000_0000;
const GENERIC_ALL: u32 = 0x1000_0000;
const ACL_REVISION: u32 = 2;
const PAGE_READWRITE: u32 = 0x04;
const PIN: u32 = 0x1;
const FROM_ADDRESS: u32 = 0x4;

type CreatePipeW = unsafe extern "system" fn(
    *const u16,
    u32,
    u32,
    u32,
    u32,
    u32,
    u32,
    *const SecurityAttributes,
) -> Handle;
type CreatePipeA = unsafe extern "system" fn(
    *const c_char,
    u32,
    u32,
    u32,
    u32,
    u32,
    u32,
    *const SecurityAttributes,
) -> Handle;

static REAL_W: OnceLock<CreatePipeW> = OnceLock::new();
static REAL_A: OnceLock<CreatePipeA> = OnceLock::new();
static INSTALL: Once = Once::new();

/// node calls this when it loads the library as an add-on. There is nothing to export: `exports` goes back as it came.
#[no_mangle]
pub extern "C" fn napi_register_module_v1(_env: *mut c_void, exports: *mut c_void) -> *mut c_void {
    INSTALL.call_once(|| unsafe { install() });
    exports
}

unsafe fn install() {
    // A worker thread that ends unloads its add-ons. The functions below must stay where they are.
    let mut own: Handle = null_mut();
    let here = napi_register_module_v1 as *const c_void;
    if GetModuleHandleExW(PIN | FROM_ADDRESS, here, &mut own) == 0 || descriptor().is_none() {
        return;
    }
    let kernel = GetModuleHandleW(wide("kernel32.dll").as_ptr());
    let wide_pipe = GetProcAddress(kernel, c"CreateNamedPipeW".as_ptr());
    let ansi_pipe = GetProcAddress(kernel, c"CreateNamedPipeA".as_ptr());
    if wide_pipe.is_null() || ansi_pipe.is_null() {
        return;
    }
    let _ = REAL_W.set(std::mem::transmute::<*const c_void, CreatePipeW>(wide_pipe));
    let _ = REAL_A.set(std::mem::transmute::<*const c_void, CreatePipeA>(ansi_pipe));
    let swaps = [
        (
            wide_pipe as usize,
            create_named_pipe_w as *const () as usize,
        ),
        (
            ansi_pipe as usize,
            create_named_pipe_a as *const () as usize,
        ),
    ];
    // node.exe holds its pipe code itself; some builds keep it in a library beside it.
    redirect(GetModuleHandleW(null()), &swaps);
    for name in ["node.dll", "libnode.dll", "uv.dll", "libuv.dll"] {
        redirect(GetModuleHandleW(wide(name).as_ptr()), &swaps);
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Points a loaded program's own list of imported functions at ours. `swaps` holds (address now, address after).
unsafe fn redirect(module: Handle, swaps: &[(usize, usize)]) {
    if module.is_null() {
        return;
    }
    let base = module as *mut u8;
    let read = |offset: usize| base.add(offset).cast::<u32>().read_unaligned() as usize;
    // MS-DOS header, then "PE\0\0", the 20-byte file header and the optional header with its table of directories.
    let optional = read(0x3C) + 24;
    let directories = if cfg!(target_pointer_width = "64") {
        112
    } else {
        96
    };
    let mut entry = read(optional + directories + 8);
    if entry == 0 {
        return;
    }
    // Import descriptors are 20 bytes: the name is the fourth field, the address list the fifth.
    while read(entry + 12) != 0 {
        let mut slot = base.add(read(entry + 16)).cast::<usize>();
        while slot.read() != 0 {
            if let Some((_, ours)) = swaps.iter().find(|(real, _)| *real == slot.read()) {
                let mut before = 0;
                if VirtualProtect(slot.cast(), size_of::<usize>(), PAGE_READWRITE, &mut before) != 0
                {
                    slot.write_volatile(*ours);
                    VirtualProtect(slot.cast(), size_of::<usize>(), before, &mut before);
                }
            }
            slot = slot.add(1);
        }
        entry += 20;
    }
}

unsafe extern "system" fn create_named_pipe_w(
    name: *const u16,
    open_mode: u32,
    pipe_mode: u32,
    instances: u32,
    out_size: u32,
    in_size: u32,
    timeout: u32,
    attributes: *const SecurityAttributes,
) -> Handle {
    let Some(real) = REAL_W.get() else {
        return usize::MAX as Handle;
    };
    let ours = named_session(attributes);
    let attributes = ours.as_ref().map_or(attributes, |ours| ours as *const _);
    real(
        name, open_mode, pipe_mode, instances, out_size, in_size, timeout, attributes,
    )
}

unsafe extern "system" fn create_named_pipe_a(
    name: *const c_char,
    open_mode: u32,
    pipe_mode: u32,
    instances: u32,
    out_size: u32,
    in_size: u32,
    timeout: u32,
    attributes: *const SecurityAttributes,
) -> Handle {
    let Some(real) = REAL_A.get() else {
        return usize::MAX as Handle;
    };
    let ours = named_session(attributes);
    let attributes = ours.as_ref().map_or(attributes, |ours| ours as *const _);
    real(
        name, open_mode, pipe_mode, instances, out_size, in_size, timeout, attributes,
    )
}

/// The caller's attributes with our permissions in the empty place, or None when the caller named its own.
unsafe fn named_session(attributes: *const SecurityAttributes) -> Option<SecurityAttributes> {
    let given = attributes.as_ref();
    if given.is_some_and(|given| !given.descriptor.is_null()) {
        return None;
    }
    Some(SecurityAttributes {
        length: size_of::<SecurityAttributes>() as u32,
        descriptor: descriptor()? as *mut c_void,
        inherit: given.map_or(0, |given| given.inherit),
    })
}

/// Full access for this user and for this Windows sign-in session, and for nobody else. Made once and kept.
fn descriptor() -> Option<usize> {
    static MADE: OnceLock<Option<usize>> = OnceLock::new();
    *MADE.get_or_init(|| unsafe { make_descriptor() })
}

unsafe fn make_descriptor() -> Option<usize> {
    let mut token: Handle = null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
        return None;
    }
    let user = token_information(token, TOKEN_USER_CLASS);
    let groups = token_information(token, TOKEN_GROUPS_CLASS);
    CloseHandle(token);
    let (user, groups) = (user?, groups?);

    let user_sid = (*user.as_ptr().cast::<SidAndAttributes>()).sid;
    let count = *groups.as_ptr().cast::<u32>() as usize;
    let first = groups
        .as_ptr()
        .cast::<u8>()
        .add(offset_of!(TokenGroups, first))
        .cast::<SidAndAttributes>();
    let session_sid = (0..count)
        .map(|index| *first.add(index))
        .find(|group| group.attributes & LOGON_SESSION == LOGON_SESSION)?
        .sid;

    // An access list is an 8-byte header, then for each entry 8 bytes and the identity.
    let size = 8 + [user_sid, session_sid]
        .into_iter()
        .map(|sid| 8 + GetLengthSid(sid) as usize)
        .sum::<usize>();
    let list = Box::leak(vec![0u64; size.div_ceil(8)].into_boxed_slice());
    let list = list.as_mut_ptr().cast::<c_void>();
    let record = Box::leak(Box::new([0u64; 8]));
    let record = record.as_mut_ptr().cast::<c_void>();
    let made = InitializeAcl(list, (size.div_ceil(8) * 8) as u32, ACL_REVISION) != 0
        && AddAccessAllowedAce(list, ACL_REVISION, GENERIC_ALL, user_sid) != 0
        && AddAccessAllowedAce(list, ACL_REVISION, GENERIC_ALL, session_sid) != 0
        && InitializeSecurityDescriptor(record, 1) != 0
        && SetSecurityDescriptorDacl(record, 1, list, 0) != 0;
    made.then_some(record as usize)
}

unsafe fn token_information(token: Handle, class: i32) -> Option<Vec<u64>> {
    let mut needed = 0;
    GetTokenInformation(token, class, null_mut(), 0, &mut needed);
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8).max(1)];
    let size = (buffer.len() * 8) as u32;
    (GetTokenInformation(token, class, buffer.as_mut_ptr().cast(), size, &mut needed) != 0)
        .then_some(buffer)
}
