//! @see https://developer.apple.com/documentation/security/seccodecopyguestwithattributes(_:_:_:_:)
//! @see https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements
//! @see https://docs.rs/security-framework/latest/security_framework/os/macos/code_signing/

use std::{
    io, mem,
    os::{
        fd::AsRawFd,
        unix::{net::UnixStream, process::parent_id},
    },
};

use core_foundation::{base::TCFType, data::CFData};
use security_framework::os::macos::code_signing::{Flags, GuestAttributes, SecCode};

use crate::error::AppError;

/// Requirement that the app and its Safari extension satisfy.
const OWN_CODE: &str = r#"anchor apple generic and certificate leaf[subject.OU] = "54K55SFZ83" and (identifier "by.plotno.skarb" or identifier "by.plotno.skarb.extension")"#;

/// Requirement that Google Chrome satisfies.
const CHROME: &str = r#"anchor apple generic and certificate leaf[subject.OU] = "EQHXZ8M8AV" and identifier "com.google.Chrome""#;

/// Checks the signature of a running process.
fn check(attributes: &GuestAttributes, requirement: &str) -> Result<(), AppError> {
    let requirement = requirement.parse().map_err(AppError::other)?;
    SecCode::copy_guest_with_attribues(None, attributes, Flags::NONE)
        .and_then(|code| code.check_validity(Flags::NONE, &requirement))
        .map_err(AppError::other)
}

/// Returns the token that identifies the process on the other side of a socket.
fn get_audit_token(stream: &UnixStream) -> Result<[u8; TOKEN_SIZE], AppError> {
    let mut token = [0; TOKEN_SIZE];
    let mut size = TOKEN_SIZE as libc::socklen_t;
    let status = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERTOKEN,
            token.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 || size as usize != TOKEN_SIZE {
        return Err(AppError::other(io::Error::last_os_error()));
    }
    Ok(token)
}

/// Size of an audit token, in bytes.
const TOKEN_SIZE: usize = mem::size_of::<[u32; 8]>();

/// Checks that the process on the other side of a socket is a part of Skarb.
pub fn check_own(stream: &UnixStream) -> Result<(), AppError> {
    let token = CFData::from_buffer(&get_audit_token(stream)?);
    let mut attributes = GuestAttributes::new();
    attributes.set_audit_token(token.as_concrete_TypeRef());
    check(&attributes, OWN_CODE)
}

/// Checks that Google Chrome started this process.
pub fn check_browser() -> Result<(), AppError> {
    let mut attributes = GuestAttributes::new();
    attributes.set_pid(parent_id() as libc::pid_t);
    check(&attributes, CHROME)
}
