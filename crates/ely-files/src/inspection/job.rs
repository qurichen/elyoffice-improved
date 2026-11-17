use std::{io, os::windows::io::AsRawHandle as _, process::Child};
use windows_sys::Win32::{Foundation::{CloseHandle, HANDLE}, System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_JOB_MEMORY, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JobObjectExtendedLimitInformation, SetInformationJobObject}};

pub(super) struct Job(HANDLE);

impl Job {
    pub fn attach(child: &Child) -> io::Result<Self> {
        // SAFETY: unnamed, non-inheritable job; both optional pointers are null.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() { return Err(io::Error::last_os_error()); }
        let job = Self(handle);
        // SAFETY: this Windows POD accepts an all-zero baseline.
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_JOB_MEMORY;
        limits.JobMemoryLimit = 2usize * 1024 * 1024 * 1024;
        // SAFETY: the buffer type and length match the information class; handles stay owned here.
        if unsafe { SetInformationJobObject(handle, JobObjectExtendedLimitInformation, (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), std::mem::size_of_val(&limits) as u32) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the child and job handles are live; only this newly spawned process is assigned.
        if unsafe { AssignProcessToJobObject(handle, child.as_raw_handle().cast()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: this instance uniquely owns the handle returned by CreateJobObjectW.
        unsafe { CloseHandle(self.0); }
    }
}
