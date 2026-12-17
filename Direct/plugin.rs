// Fono's stereo audio effect. The documented host lifecycle is the only
// entry point. No threads, file operations or allocations in process().
#![allow(unsafe_op_in_unsafe_fn)]
#[path = "../src/bus.rs"]
mod bus;
#[path = "../src/voice.rs"]
mod voice;
use std::{ffi::c_void, ptr};

type Dispatch = unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize;
type Process = unsafe extern "C" fn(*mut Effect, *const *const f32, *const *mut f32, i32);

#[repr(C)]
pub struct Effect {
    magic: i32,
    dispatch: Dispatch,
    process: Process,
    set: unsafe extern "C" fn(*mut Effect, i32, f32),
    get: unsafe extern "C" fn(*mut Effect, i32) -> f32,
    programs: i32,
    parameters: i32,
    inputs: i32,
    outputs: i32,
    flags: i32,
    reserved: [isize; 2],
    delay: i32,
    quality: [i32; 2],
    ratio: f32,
    object: *mut c_void,
    user: *mut c_void,
    id: i32,
    version: i32,
    replace: Process,
    double: *mut c_void,
    future: [u8; 56],
}

struct State {
    map: Option<bus::Mapping>,
    reader: bus::Reader,
    slot: u32,
    rate: f64,
    envelope: f32,
    voice: voice::Chain,
}

unsafe extern "C" fn dispatch(
    e: *mut Effect,
    cmd: i32,
    _index: i32,
    value: isize,
    data: *mut c_void,
    opt: f32,
) -> isize {
    if e.is_null() {
        return 0;
    }
    let text = |bytes: &[u8]| {
        if data.is_null() {
            return 0;
        }
        ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast(), bytes.len());
        1
    };
    match cmd {
        0 => 1,
        1 => {
            drop(Box::from_raw((*e).object.cast::<State>()));
            drop(Box::from_raw(e));
            1
        }
        6 => text(b"Mic\0"),
        8 => text(b"Slot\0"),
        10 => {
            if opt.is_finite() {
                let s = &mut *(*e).object.cast::<State>();
                s.rate = opt as f64;
                s.voice.set_rate(opt);
            }
            1
        }
        12 if value != 0 => {
            let s = &mut *(*e).object.cast::<State>();
            s.map = bus::Mapping::open(bus::PATH).ok();
            s.reader = Default::default();
            1
        }
        35 => 1,
        45 | 48 => text(b"Fono Direct\0"),
        47 => text(b"Fono\0"),
        49 => 1,
        58 => 2400,
        _ => 0,
    }
}
unsafe extern "C" fn set(e: *mut Effect, index: i32, v: f32) {
    if index == 0 && !e.is_null() {
        (*(*e).object.cast::<State>()).slot = (v.clamp(0., 1.) * 1048576.).round() as u32;
    }
}
unsafe extern "C" fn get(e: *mut Effect, index: i32) -> f32 {
    if index == 0 && !e.is_null() {
        (*(*e).object.cast::<State>()).slot as f32 / 1048576.
    } else {
        0.
    }
}

unsafe extern "C" fn process(
    e: *mut Effect,
    inputs: *const *const f32,
    outputs: *const *mut f32,
    frames: i32,
) {
    if e.is_null() || inputs.is_null() || outputs.is_null() || frames <= 0 {
        return;
    }
    let s = &mut *(*e).object.cast::<State>();
    let (a, b) = (*inputs, *inputs.add(1));
    let (x, y) = (*outputs, *outputs.add(1));
    if a.is_null() || b.is_null() || x.is_null() || y.is_null() {
        return;
    }
    let n = frames as usize;
    let active = s
        .map
        .as_ref()
        .map(|m| m.page())
        .filter(|p| s.reader.begin(p, s.slot, s.rate, n));
    let Some(page) = active else {
        ptr::copy(a, x, n);
        ptr::copy(b, y, n);
        s.envelope = 1.;
        s.voice.set(Default::default());
        return;
    };
    // Voice effects only run while Fono feeds this microphone. Without
    // Fono, the original signal passes through unchanged.
    s.voice.set(voice::Params::unpack(page.voice()));
    let effects = s.voice.params().active();
    let release = (1. / (0.09 * s.rate)) as f32;
    for i in 0..n {
        let clip = s.reader.next(page);
        let (mut l, mut r) = (*a.add(i), *b.add(i));
        if effects {
            l = s.voice.process((l + r) * 0.5);
            r = l;
        }
        let left = l * s.reader.gain + clip;
        let right = r * s.reader.gain + clip;
        let peak = left.abs().max(right.abs());
        let target = 0.96 / peak.max(0.96);
        s.envelope = target.min(s.envelope + (1. - s.envelope) * release);
        *x.add(i) = left * s.envelope;
        *y.add(i) = right * s.envelope;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn VSTPluginMain(_host: *const c_void) -> *mut Effect {
    let state = Box::new(State {
        map: None,
        reader: Default::default(),
        slot: 0,
        rate: 48000.,
        envelope: 1.,
        voice: voice::Chain::new(48000),
    });
    Box::into_raw(Box::new(Effect {
        magic: 0x56737450,
        dispatch,
        process,
        set,
        get,
        programs: 1,
        parameters: 1,
        inputs: 2,
        outputs: 2,
        flags: 16,
        reserved: [0; 2],
        delay: 0,
        quality: [0; 2],
        ratio: 1.,
        object: Box::into_raw(state).cast(),
        user: ptr::null_mut(),
        id: 0x466e4d78,
        version: 1,
        replace: process,
        double: ptr::null_mut(),
        future: [0; 56],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs::File, sync::Arc};
    #[test]
    fn host_lifecycle_and_two_independent_microphones() {
        assert_eq!(size_of::<Effect>(), 192);
        let path = std::env::temp_dir().join(format!("fono-bus-{}.dat", std::process::id()));
        File::create_new(&path)
            .unwrap()
            .set_len(bus::SIZE as u64)
            .unwrap();
        let mapping = Arc::new(bus::Mapping::open(path.to_str().unwrap()).unwrap());
        let mut writer = bus::Writer::new(mapping.clone(), 123, 48000, 100);
        for _ in 0..1440 {
            writer.add(0.375);
        }
        writer.publish(100, [0; 4]);
        unsafe {
            let client = VSTPluginMain(ptr::null());
            let e = &*client;
            (e.dispatch)(client, 0, 0, 0, ptr::null_mut(), 0.);
            (e.dispatch)(client, 10, 0, 0, ptr::null_mut(), 48000.);
            (e.dispatch)(client, 12, 0, 1, ptr::null_mut(), 0.);
            (*e.object.cast::<State>()).map =
                Some(bus::Mapping::open(path.to_str().unwrap()).unwrap());
            let input = [0.25f32; 480];
            let run = || {
                let mut out = [0f32; 480];
                let mut other = [0f32; 480];
                (e.replace)(
                    client,
                    [input.as_ptr(), input.as_ptr()].as_ptr(),
                    [out.as_mut_ptr(), other.as_mut_ptr()].as_ptr(),
                    480,
                );
                assert_eq!(out, other);
                out
            };
            (e.set)(client, 0, 124. / 1048576.);
            assert_eq!(run(), input);
            assert!(!mapping.page().connected());
            (e.set)(client, 0, 123. / 1048576.);
            assert_eq!(run(), [0.625; 480]);
            assert!(mapping.page().connected());
            for _ in 0..480 {
                writer.add(0.375);
            }
            writer.publish(0, [0; 4]);
            assert_eq!(run(), [0.375; 480]);
            // Gate on a quiet microphone: only the clip remains.
            let quiet = [0.0001f32; 480];
            let mut out = [0f32; 480];
            let mut other = [0f32; 480];
            for _ in 0..200 {
                for _ in 0..480 {
                    writer.add(0.25);
                }
                writer.publish(100, voice::Params { gate: Some(40), ..Default::default() }.pack());
                (e.replace)(
                    client,
                    [quiet.as_ptr(), quiet.as_ptr()].as_ptr(),
                    [out.as_mut_ptr(), other.as_mut_ptr()].as_ptr(),
                    480,
                );
            }
            assert!(out.iter().all(|v| (v - 0.25).abs() < 1e-4));
            assert_eq!(out, other);
            writer.publish(0, [0; 4]);
            drop(writer);
            assert_eq!(run(), input);
            (e.dispatch)(client, 1, 0, 0, ptr::null_mut(), 0.);
        }
        drop(mapping);
        std::fs::remove_file(path).unwrap();
    }
}
