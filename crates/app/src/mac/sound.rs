//! The sound of the Mac itself: everything that its programs play, whatever speaker they use.
//!
//! Apple calls it a tap. It is packed into a device that only this program can see. The way it is packed follows cpal
//! (Apache 2.0), whose own tap hears one speaker only and which cannot open a device that is not in the public list.
#![allow(unsafe_code)]

use super::Right;
use objc2::AnyThread;
use objc2_core_audio::{
    AudioConvertHostTimeToNanos, AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID,
    AudioDeviceStart, AudioDeviceStop, AudioGetCurrentHostTime, AudioHardwareCreateAggregateDevice,
    AudioHardwareCreateProcessTap, AudioHardwareDestroyAggregateDevice, AudioHardwareDestroyProcessTap,
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, CATapDescription, CATapMuteBehavior,
    kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey, kAudioAggregateDeviceTapAutoStartKey,
    kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey, kAudioHardwarePropertyDefaultOutputDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
    kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey, kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{
    AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, AudioTimeStampFlags, kAudioFormatFlagIsFloat,
};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSObject, NSString};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::NonNull;

type Take = Box<dyn Fn(&[f32], f64) + Send + Sync>;

/// Everything here is made in `new` and taken away in `drop`, in the opposite order.
pub struct Tap {
    pub channels: usize,
    pub rate: u32,
    /// The speaker that the Mac used when this was made.
    speaker: AudioObjectID,
    tap: AudioObjectID,
    device: AudioObjectID,
    listener: AudioDeviceIOProcID,
    /// The device holds its address until the listener is gone. A thin box, because the address has to fit in one word.
    take: Box<Take>,
}

impl Tap {
    /// Gets everything ready. `take` will be called with each bit of sound and the time when it began, on a thread that must
    /// not wait.
    pub fn new(take: Take) -> Result<Self, String> {
        // No program is left out. This one plays nothing.
        let wish = unsafe {
            let wish =
                CATapDescription::initStereoGlobalTapButExcludeProcesses(CATapDescription::alloc(), &NSArray::new());
            wish.setName(&NSString::from_str("Talkthread"));
            wish.setPrivate(true);
            wish.setMuteBehavior(CATapMuteBehavior::Unmuted);
            wish
        };
        let mut tap: AudioObjectID = 0;
        good("tap", unsafe { AudioHardwareCreateProcessTap(Some(&wish), &mut tap) })?;
        let mut made =
            Self { channels: 0, rate: 0, speaker: speaker(), tap, device: 0, listener: None, take: Box::new(take) };

        let shape = shape(tap)?;
        if shape.mFormatFlags & kAudioFormatFlagIsFloat == 0 || shape.mBitsPerChannel != 32 {
            return Err("The sound of this Mac has a form that is not known here".into());
        }
        (made.channels, made.rate) = (shape.mChannelsPerFrame as usize, shape.mSampleRate as u32);

        let id = unsafe { wish.UUID().UUIDString() };
        let part =
            dictionary(&[(kAudioSubTapUIDKey, &id), (kAudioSubTapDriftCompensationKey, &NSNumber::new_bool(true))]);
        let whole = dictionary(&[
            (kAudioAggregateDeviceNameKey, &NSString::from_str("Talkthread")),
            (kAudioAggregateDeviceUIDKey, &NSString::from_str(&format!("org.talkthread.tap.{id}"))),
            (kAudioAggregateDeviceIsPrivateKey, &NSNumber::new_bool(true)),
            (kAudioAggregateDeviceTapAutoStartKey, &NSNumber::new_bool(true)),
            (kAudioAggregateDeviceTapListKey, &NSArray::from_slice(&[&*part])),
        ]);
        // Both frameworks use the same dictionary under two names.
        let whole = unsafe { &*(&raw const *whole).cast::<CFDictionary>() };
        good("device", unsafe { AudioHardwareCreateAggregateDevice(whole, NonNull::from(&mut made.device)) })?;
        let address = (&raw const *made.take).cast_mut().cast();
        let listener = NonNull::from(&mut made.listener);
        good("listener", unsafe { AudioDeviceCreateIOProcID(made.device, Some(heard), address, listener) })?;
        Ok(made)
    }

    /// Begins to listen. At the first time macOS asks the user, and this may wait for the answer.
    pub fn start(&self) -> Result<(), String> {
        good("start", unsafe { AudioDeviceStart(self.device, self.listener) })
    }

    /// Whether the sound now comes in another form, for example because headphones were connected.
    pub fn stale(&self) -> bool {
        let same = |now: AudioStreamBasicDescription| {
            (now.mChannelsPerFrame as usize, now.mSampleRate as u32) == (self.channels, self.rate)
        };
        speaker() != self.speaker || !shape(self.tap).is_ok_and(same)
    }
}

/// Seconds on the clock by which all sound devices give their times. It stands still while the Mac sleeps.
pub fn clock() -> f64 {
    seconds(unsafe { AudioGetCurrentHostTime() })
}

fn seconds(ticks: u64) -> f64 {
    unsafe { AudioConvertHostTimeToNanos(ticks) as f64 / 1e9 }
}

impl Drop for Tap {
    fn drop(&mut self) {
        unsafe {
            if self.listener.is_some() {
                AudioDeviceStop(self.device, self.listener);
                AudioDeviceDestroyIOProcID(self.device, self.listener);
            }
            if self.device != 0 {
                AudioHardwareDestroyAggregateDevice(self.device);
            }
            AudioHardwareDestroyProcessTap(self.tap);
        }
    }
}

fn good(what: &str, status: i32) -> Result<(), String> {
    if status == 0 { Ok(()) } else { Err(format!("The sound of this Mac cannot be heard ({what} {status})")) }
}

fn shape(tap: AudioObjectID) -> Result<AudioStreamBasicDescription, String> {
    let mut shape = std::mem::MaybeUninit::<AudioStreamBasicDescription>::zeroed();
    read(tap, kAudioTapPropertyFormat, size_of::<AudioStreamBasicDescription>(), NonNull::from(&mut shape).cast())?;
    Ok(unsafe { shape.assume_init() }) // numbers only, for which zero is a value too
}

/// The speaker that the Mac uses now, or 0.
fn speaker() -> AudioObjectID {
    let (mut id, system) = (0, kAudioObjectSystemObject as AudioObjectID);
    let there =
        read(system, kAudioHardwarePropertyDefaultOutputDevice, size_of_val(&id), NonNull::from(&mut id).cast());
    there.map_or(0, |()| id)
}

fn read(object: AudioObjectID, what: u32, size: usize, into: NonNull<c_void>) -> Result<(), String> {
    let what = AudioObjectPropertyAddress {
        mSelector: what,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut size = size as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(object, NonNull::from(&what), 0, std::ptr::null(), NonNull::from(&mut size), into)
    };
    good("form", status)
}

/// macOS calls this for each bit of sound. The channels lie one after the other in one buffer.
unsafe extern "C-unwind" fn heard(
    _device: AudioObjectID,
    _now: NonNull<AudioTimeStamp>,
    sound: NonNull<AudioBufferList>,
    when: NonNull<AudioTimeStamp>,
    _out: NonNull<AudioBufferList>,
    _out_when: NonNull<AudioTimeStamp>,
    take: *mut c_void,
) -> i32 {
    unsafe {
        let (sound, take) = (sound.as_ref(), &*take.cast::<Take>());
        let buffer = &sound.mBuffers[0];
        if sound.mNumberBuffers > 0 && !buffer.mData.is_null() {
            let length = buffer.mDataByteSize as usize / size_of::<f32>();
            let when = when.as_ref();
            let known = when.mFlags.contains(AudioTimeStampFlags::HostTimeValid);
            take(
                std::slice::from_raw_parts(buffer.mData.cast::<f32>(), length),
                if known { seconds(when.mHostTime) } else { clock() },
            );
        }
    }
    0
}

fn dictionary(entries: &[(&CStr, &NSObject)]) -> objc2::rc::Retained<NSDictionary<NSString, NSObject>> {
    let keys: Vec<_> = entries.iter().map(|(key, _)| NSString::from_str(&key.to_string_lossy())).collect();
    let keys: Vec<&NSString> = keys.iter().map(|key| &**key).collect();
    let values: Vec<&NSObject> = entries.iter().map(|(_, value)| *value).collect();
    NSDictionary::from_slices(&keys, &values)
}

unsafe extern "C" {
    fn dlopen(file: *const c_char, how: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Whether the user lets this program hear the Mac. Without the right macOS gives silence and no error, and Apple has no
/// public question for it. This one is known from AudioCap (https://github.com/insidegui/AudioCap). If a later macOS does
/// not have it any more, the answer is "not asked yet", and a recording simply tries.
pub fn right() -> Right {
    type Question = unsafe extern "C" fn(*const NSString, *const c_void) -> c_int;
    let answer = unsafe {
        let library = dlopen(c"/System/Library/PrivateFrameworks/TCC.framework/TCC".as_ptr(), 1);
        let question = if library.is_null() { library } else { dlsym(library, c"TCCAccessPreflight".as_ptr()) };
        if question.is_null() {
            return Right::Unasked;
        }
        let question = std::mem::transmute::<*mut c_void, Question>(question);
        question(&raw const *NSString::from_str("kTCCServiceAudioCapture"), std::ptr::null())
    };
    match answer {
        0 => Right::Given,
        1 => Right::Refused,
        _ => Right::Unasked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is started here, so macOS asks nobody.
    #[test]
    fn everything_is_ready_to_hear_the_mac() {
        for _ in 0..2 {
            let tap = Tap::new(Box::new(|_, _| {})).unwrap();
            assert!((1..=2).contains(&tap.channels) && tap.rate >= 16000, "{} {}", tap.channels, tap.rate);
            assert!(!tap.stale(), "nothing has changed in this moment");
        }
    }
}
