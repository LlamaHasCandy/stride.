//! Windows Hello/PIN consent. No account password or verification token reaches JS.
use windows::{core::HSTRING,Security::Credentials::UI::{UserConsentVerifier,UserConsentVerificationResult},Win32::{Foundation::HWND,System::WinRT::{IUserConsentVerifierInterop,RoInitialize,RoUninitialize,RO_INIT_MULTITHREADED}}};
pub fn availability()->Result<i32,String>{
    unsafe{RoInitialize(RO_INIT_MULTITHREADED)}.map_err(|_|"Windows verification initialization failed.")?;
    let result=UserConsentVerifier::CheckAvailabilityAsync().and_then(|operation|operation.join()).map(|value|value.0).map_err(|_|"Windows verification availability could not be queried.".into());unsafe{RoUninitialize()};result
}
pub fn verify(owner:isize,cancelled:&std::sync::atomic::AtomicBool)->Result<(),String>{
    if owner==0{return Err("Windows verification needs an open Stride window.".into());}
    unsafe{RoInitialize(RO_INIT_MULTITHREADED)}.map_err(|_|"Windows verification could not initialize. The password remains hidden.")?;
    struct Apartment;impl Drop for Apartment{fn drop(&mut self){unsafe{RoUninitialize()}}}let _apartment=Apartment;
    let factory: IUserConsentVerifierInterop=windows::core::factory::<UserConsentVerifier,IUserConsentVerifierInterop>().map_err(|_|"Windows verification is unavailable. Configure Windows Hello or a PIN; the password remains hidden.")?;
    let operation:windows_future::IAsyncOperation<UserConsentVerificationResult>=unsafe{factory.RequestVerificationForWindowAsync(HWND(owner as *mut _),&HSTRING::from("Verify your identity to access a saved Stride password"))}.map_err(|_|"Windows could not open verification. The password remains hidden.")?;
    let started=std::time::Instant::now();
    while operation.Status().map_err(|_|"Windows verification status is unavailable.")?==windows_future::AsyncStatus::Started{
        if cancelled.load(std::sync::atomic::Ordering::Acquire)||started.elapsed()>std::time::Duration::from_secs(120){let _=operation.Cancel();return Err("Windows verification was cancelled or timed out. The password remains hidden.".into());}
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let result=operation.GetResults().map_err(|_|"Windows verification failed. The password remains hidden.")?;
    if result!=UserConsentVerificationResult::Verified{return Err("Windows verification was cancelled or unavailable. No password was revealed or copied.".into());}Ok(())
}
