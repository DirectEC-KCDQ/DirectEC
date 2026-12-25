// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::ffi::{c_char, c_void};

const INPUT: u32 = 0;
const OUTPUT: u32 = 1;
const INSIDE: u32 = 3;
const CONSTANT: u32 = 4;

const U8: u32 = 0x0408;
const I8: u32 = 0x0308;
const U32: u32 = 0x0132;

#[repr(C)]
#[derive(Clone, Copy)]
struct Scale {
    is_defined: u32,
    encoding: u32,
    scale: f32,
    offset: i32,
    room: [u64; 3],
}

impl Scale {
    const NONE: Self = Self {
        is_defined: 0x7fff_ffff,
        encoding: 0x7fff_ffff,
        scale: 0.0,
        offset: 0,
        room: [0; 3],
    };

    const fn of(scale: f32) -> Self {
        Self {
            is_defined: 1,
            encoding: 0,
            scale,
            offset: 0,
            room: [0; 3],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Tensor {
    version: u32,
    aligned: u32,
    id: u32,
    name: *const c_char,
    kind: u32,
    layout: u32,
    number: u32,
    scale: Scale,
    rank: u32,
    dimensions: *mut u32,
    memory: u32,
    data: *mut c_void,
    bytes: u32,
    room: [u64; 3],
}

#[repr(C)]
struct Parameter {
    kind: u32,
    name: *const c_char,
    value: Tensor,
}

#[repr(C)]
struct Operation {
    version: u32,
    name: *const c_char,
    package: *const c_char,
    kind: *const c_char,
    parameter_count: u32,
    parameters: *mut Parameter,
    input_count: u32,
    inputs: *mut Tensor,
    output_count: u32,
    outputs: *mut Tensor,
}

#[cfg(target_os = "android")]
pub use android::{is_there, Processor};

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use crate::follow::Engine;
    use crate::search::{self, Search, MOST};
    use std::ffi::{CStr, CString};
    use std::mem::transmute;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;
    type Code = u64;

    const CORNERS: (u32, u32, u32) = (0x40, 0x60, 0x80);

    const BACKEND_CREATE: usize = 1;
    const BACKEND_FREE: usize = 8;
    const CONTEXT_CREATE: usize = 9;
    const CONTEXT_FREE: usize = 14;
    const GRAPH_CREATE: usize = 15;
    const GRAPH_ADD: usize = 18;
    const GRAPH_FINALIZE: usize = 19;
    const GRAPH_EXECUTE: usize = 21;
    const TENSOR_CREATE: usize = 24;
    const DEVICE_INFRASTRUCTURE: usize = 39;
    const DEVICE_CREATE: usize = 40;
    const DEVICE_FREE: usize = 43;

    #[repr(C)]
    struct Provider {
        backend: u32,
        name: *const c_char,
        versions: [u32; 6],
        functions: [*const c_void; 64],
    }

    struct Interface(&'static Provider);

    #[repr(C)]
    struct Within {
        flags: u64,
        unused: [u64; 4],
        namespace: *mut c_void,
    }

    fn library() -> Result<*mut c_void, String> {
        const NAME: &CStr = c"libQnnHtp.so";
        const USE_NAMESPACE: u64 = 0x200;
        type Namespace = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type Open = unsafe extern "C" fn(*const c_char, i32, *const Within) -> *mut c_void;
        unsafe {
            let library = libc::dlopen(NAME.as_ptr(), libc::RTLD_NOW);
            if !library.is_null() {
                return Ok(library);
            }
            let linker = libc::dlopen(c"libdl_android.so".as_ptr(), libc::RTLD_NOW);
            let open = libc::dlsym(libc::RTLD_DEFAULT, c"android_dlopen_ext".as_ptr());
            if linker.is_null() || open.is_null() {
                return Err(why());
            }
            let find = libc::dlsym(linker, c"android_get_exported_namespace".as_ptr());
            if find.is_null() {
                return Err(why());
            }
            let namespace = transmute::<*mut c_void, Namespace>(find)(c"sphal".as_ptr());
            if namespace.is_null() {
                return Err("no namespace of drivers".into());
            }
            let within = Within {
                flags: USE_NAMESPACE,
                unused: [0; 4],
                namespace,
            };
            let library =
                transmute::<*mut c_void, Open>(open)(NAME.as_ptr(), libc::RTLD_NOW, &within);
            (!library.is_null()).then_some(library).ok_or_else(why)
        }
    }

    fn why() -> String {
        unsafe {
            let error = libc::dlerror();
            match error.is_null() {
                true => "no library".into(),
                false => CStr::from_ptr(error).to_string_lossy().into_owned(),
            }
        }
    }

    impl Interface {
        fn open() -> Result<Self, String> {
            type Providers = unsafe extern "C" fn(*mut *const *const Provider, *mut u32) -> Code;
            let library = library()?;
            unsafe {
                let get = libc::dlsym(library, c"QnnInterface_getProviders".as_ptr());
                if get.is_null() {
                    return Err("another interface".into());
                }
                let (mut all, mut count) = (null(), 0);
                let code = transmute::<*mut c_void, Providers>(get)(&mut all, &mut count);
                if code != 0 || count == 0 || all.is_null() {
                    return Err(format!("no provider: {code:#x}"));
                }
                let provider = &**all;
                if provider.versions[0] != 2 || provider.versions[1] < 10 {
                    return Err(format!("version {:?}", provider.versions));
                }
                Ok(Self(provider))
            }
        }

        fn function(&self, place: usize) -> *const c_void {
            self.0.functions[place]
        }
    }

    macro_rules! ask {
        ($interface:expr, $place:expr, fn($($kind:ty),* $(,)?), $($value:expr),* $(,)?) => {{
            let function = $interface.function($place);
            transmute::<*const c_void, unsafe extern "C" fn($($kind),*) -> Code>(function)($($value),*)
        }};
    }

    fn checked(code: Code, what: &str) -> Result<(), String> {
        (code == 0)
            .then_some(())
            .ok_or_else(|| format!("{what}: {code:#x}"))
    }

    struct Session {
        interface: Interface,
        backend: Handle,
        device: Handle,
        context: Handle,
        hurry: Option<(unsafe extern "C" fn(u32) -> Code, u32)>,
    }

    impl Session {
        fn open() -> Result<Self, String> {
            let mut session = Self {
                interface: Interface::open()?,
                backend: null_mut(),
                device: null_mut(),
                context: null_mut(),
                hurry: None,
            };
            unsafe {
                let code = ask!(
                    session.interface,
                    BACKEND_CREATE,
                    fn(Handle, *const c_void, *mut Handle),
                    null_mut(),
                    null(),
                    &mut session.backend
                );
                checked(code, "no backend")?;
                let code = ask!(
                    session.interface,
                    DEVICE_CREATE,
                    fn(Handle, *const c_void, *mut Handle),
                    null_mut(),
                    null(),
                    &mut session.device
                );
                checked(code, "no processor")?;
                let code = ask!(
                    session.interface,
                    CONTEXT_CREATE,
                    fn(Handle, Handle, *const c_void, *mut Handle),
                    session.backend,
                    session.device,
                    null(),
                    &mut session.context
                );
                checked(code, "no context")?;
            }
            session.hurry();
            Ok(session)
        }
    }

    #[repr(C)]
    struct Infrastructure {
        kind: u32,
        create: Option<unsafe extern "C" fn(u32, u32, *mut u32) -> Code>,
        destroy: Option<unsafe extern "C" fn(u32) -> Code>,
        set: Option<unsafe extern "C" fn(u32, *const *const [u32; 17]) -> Code>,
    }

    impl Session {
        fn hurry(&mut self) {
            unsafe {
                let mut known: *const Infrastructure = null();
                let code = ask!(
                    self.interface,
                    DEVICE_INFRASTRUCTURE,
                    fn(*mut *const Infrastructure),
                    &mut known
                );
                let Some(known) = known.as_ref().filter(|_| code == 0) else {
                    return;
                };
                let (Some(create), Some(set)) = (known.create, known.set) else {
                    return;
                };
                let mut number = 0;
                if create(0, 0, &mut number) != 0 {
                    return;
                }
                self.hurry = known.destroy.map(|destroy| (destroy, number));
                let (least, usual, most) = CORNERS;
                let clock = [
                    1, number, 1, 1, 1, 1, 100, 1, 0, 1, least, usual, most, 1, least, usual, most,
                ];
                set(number, [&raw const clock, null()].as_ptr());
            }
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            unsafe {
                if let Some((destroy, number)) = self.hurry {
                    destroy(number);
                }
                if !self.context.is_null() {
                    ask!(
                        self.interface,
                        CONTEXT_FREE,
                        fn(Handle, Handle),
                        self.context,
                        null_mut()
                    );
                }
                if !self.device.is_null() {
                    ask!(self.interface, DEVICE_FREE, fn(Handle), self.device);
                }
                if !self.backend.is_null() {
                    ask!(self.interface, BACKEND_FREE, fn(Handle), self.backend);
                }
            }
        }
    }

    pub fn is_there() -> bool {
        Session::open().is_ok()
    }

    #[derive(Default)]
    struct Kept {
        names: Vec<CString>,
        dimensions: Vec<Box<[u32]>>,
        bytes: Vec<Box<[u8]>>,
    }

    struct Graph<'a> {
        session: &'a Session,
        handle: Handle,
        kept: Kept,
    }

    impl Graph<'_> {
        fn name(&mut self, text: &str) -> *const c_char {
            self.kept.names.push(CString::new(text).unwrap_or_default());
            self.kept.names[self.kept.names.len() - 1].as_ptr()
        }

        fn tensor(
            &mut self,
            name: &str,
            kind: u32,
            number: u32,
            scale: Scale,
            shape: &[u32],
            content: Option<&[u8]>,
        ) -> Result<Tensor, String> {
            self.kept.dimensions.push(shape.into());
            let last = self.kept.dimensions.len() - 1;
            let dimensions = self.kept.dimensions[last].as_mut_ptr();
            let (mut data, mut bytes) = (null_mut(), 0);
            if let Some(content) = content {
                self.kept.bytes.push(content.into());
                let last = self.kept.bytes.len() - 1;
                data = self.kept.bytes[last].as_mut_ptr().cast();
                bytes = content.len() as u32;
            }
            let mut tensor = Tensor {
                version: 1,
                aligned: 0,
                id: 0,
                name: self.name(name),
                kind,
                layout: 0,
                number,
                scale,
                rank: shape.len() as u32,
                dimensions,
                memory: 0,
                data,
                bytes,
                room: [0; 3],
            };
            let interface = &self.session.interface;
            let code = unsafe {
                ask!(
                    interface,
                    TENSOR_CREATE,
                    fn(Handle, *mut Tensor),
                    self.handle,
                    &mut tensor
                )
            };
            checked(code, name).map(|()| tensor)
        }

        fn numbers(&mut self, name: &str, shape: &[u32], values: &[u32]) -> Result<Tensor, String> {
            let bytes: Vec<u8> = values
                .iter()
                .flat_map(|value| value.to_ne_bytes())
                .collect();
            self.tensor(name, CONSTANT, U32, Scale::NONE, shape, Some(&bytes))
        }

        fn window(
            &mut self,
            name: &str,
            stride: u32,
            around: [u32; 4],
        ) -> Result<Vec<(&'static str, Tensor)>, String> {
            Ok(vec![
                (
                    "stride",
                    self.numbers(&format!("{name}_stride"), &[2], &[stride, stride])?,
                ),
                (
                    "pad_amount",
                    self.numbers(&format!("{name}_pad"), &[2, 2], &around)?,
                ),
            ])
        }

        fn add(
            &mut self,
            kind: &str,
            parameters: Vec<(&str, Tensor)>,
            inputs: &[Tensor],
            output: Tensor,
        ) -> Result<(), String> {
            let mut parameters: Vec<_> = parameters
                .into_iter()
                .map(|(name, value)| Parameter {
                    kind: 1,
                    name: self.name(name),
                    value,
                })
                .collect();
            let mut inputs = inputs.to_vec();
            let mut outputs = [output];
            let label = format!("{kind}{}", self.kept.names.len());
            let operation = Operation {
                version: 1,
                name: self.name(&label),
                package: c"qti.aisw".as_ptr(),
                kind: self.name(kind),
                parameter_count: parameters.len() as u32,
                parameters: parameters.as_mut_ptr(),
                input_count: inputs.len() as u32,
                inputs: inputs.as_mut_ptr(),
                output_count: 1,
                outputs: outputs.as_mut_ptr(),
            };
            let interface = &self.session.interface;
            let code = unsafe {
                ask!(
                    interface,
                    GRAPH_ADD,
                    fn(Handle, *const Operation),
                    self.handle,
                    &operation
                )
            };
            checked(code, &label)
        }
    }

    struct Ready {
        search: Search,
        graph: Handle,
        inputs: [Tensor; 2],
        output: Tensor,
        _kept: Kept,
    }

    pub struct Processor {
        all: Vec<Ready>,
        session: Session,
    }

    unsafe impl Send for Processor {}

    fn describe(session: &Session, search: Search, name: &str) -> Result<Ready, String> {
        let label = CString::new(name).unwrap_or_default();
        let mut handle = null_mut();
        let code = unsafe {
            ask!(
                session.interface,
                GRAPH_CREATE,
                fn(Handle, *const c_char, *const c_void, *mut Handle),
                session.context,
                label.as_ptr(),
                null(),
                &mut handle
            )
        };
        checked(code, "no graph")?;
        let mut graph = Graph {
            session,
            handle,
            kept: Kept::default(),
        };
        let (size, blocks) = (search.size, search.size.blocks());
        let (height, width) = (size.height as u32, size.width as u32);
        let (sides, reach) = (search.side(), search.reach as u32);
        let (side, choices) = (sides as u32, search.choices() as u32);
        let whole = Scale::of(1.0 / 255.0);
        let fine = Scale::of(MOST as f32 / 255.0 / 255.0);
        let one = [1, height, width, 1];
        let all = [1, height, width, choices];
        let here = graph.tensor("here", INPUT, U8, whole, &one, None)?;
        let there = graph.tensor("there", INPUT, U8, whole, &one, None)?;

        let ones = |count: usize, is_one: &dyn Fn(usize) -> bool| -> Vec<u8> {
            (0..count)
                .map(|place| if is_one(place) { 127 } else { 0 })
                .collect()
        };
        let unit = Scale::of(1.0 / 127.0);
        let weights = ones(sides * sides, &|place| place / sides == place % sides);
        let shape = [1, side, 1, side];
        let lines = graph.tensor("lines", CONSTANT, I8, unit, &shape, Some(&weights))?;
        let along = graph.tensor("along", INSIDE, U8, whole, &[1, height, width, side], None)?;
        let settings = graph.window("along", 1, [0, 0, reach, reach])?;
        graph.add("Conv2d", settings, &[there, lines], along)?;
        let weights = ones(sides * sides * search.choices(), &|place| {
            let (rest, choice) = (place / search.choices(), place % search.choices());
            rest % sides == choice / sides && rest / sides == choice % sides
        });
        let shape = [side, 1, side, choices];
        let columns = graph.tensor("columns", CONSTANT, I8, unit, &shape, Some(&weights))?;
        let moved = graph.tensor("moved", INSIDE, U8, whole, &all, None)?;
        let settings = graph.window("moved", 1, [reach, reach, 0, 0])?;
        graph.add("Conv2d", settings, &[along, columns], moved)?;

        let less = graph.tensor("less", INSIDE, U8, fine, &all, None)?;
        graph.add("ElementWiseSubtract", vec![], &[here, moved], less)?;
        let more = graph.tensor("more", INSIDE, U8, fine, &all, None)?;
        graph.add("ElementWiseSubtract", vec![], &[moved, here], more)?;
        let mut mean = graph.tensor("gap", INSIDE, U8, fine, &all, None)?;
        graph.add("ElementWiseAdd", vec![], &[less, more], mean)?;

        let weights: Vec<u8> = (search::AROUND.iter().flatten())
            .flat_map(|&weight| vec![weight as u8; search.choices()])
            .collect();
        let part = Scale::of(1.0 / search::ALL_AROUND as f32);
        let shape = [3, 3, 1, choices];
        let around = graph.tensor("around", CONSTANT, I8, part, &shape, Some(&weights))?;
        let last = search::PASSES.len() - 1;
        for (turn, pass) in search::PASSES.iter().enumerate() {
            let shape = match turn {
                0 => [1, height / 2, width / 2, choices],
                _ => [1, blocks.height as u32, blocks.width as u32, choices],
            };
            let name = format!("mean{turn}");
            let kind = if turn == last { OUTPUT } else { INSIDE };
            let next = graph.tensor(&name, kind, U8, fine, &shape, None)?;
            let (before, after) = (pass.before as u32, pass.after as u32);
            let settings =
                graph.window(&name, pass.stride as u32, [before, after, before, after])?;
            graph.add("DepthWiseConv2d", settings, &[mean, around], next)?;
            mean = next;
        }

        let kept = std::mem::take(&mut graph.kept);
        let code = unsafe {
            ask!(
                session.interface,
                GRAPH_FINALIZE,
                fn(Handle, Handle, Handle),
                handle,
                null_mut(),
                null_mut()
            )
        };
        checked(code, "not compiled")?;
        Ok(Ready {
            search,
            graph: handle,
            inputs: [here, there],
            output: mean,
            _kept: kept,
        })
    }

    impl Processor {
        pub fn new(searches: &[Search]) -> Result<Self, String> {
            let session = Session::open()?;
            let all = (searches.iter().enumerate())
                .map(|(level, &search)| describe(&session, search, &format!("search{level}")))
                .collect::<Result<_, _>>()?;
            Ok(Self { all, session })
        }
    }

    impl Engine for Processor {
        fn costs(&mut self, level: usize, here: &[u8], there: &[u8]) -> Result<Vec<u8>, String> {
            let ready = &mut self.all[level];
            let size = ready.search.size;
            assert!(here.len() == size.texels() && there.len() == size.texels());
            for (tensor, content) in ready.inputs.iter_mut().zip([here, there]) {
                tensor.data = content.as_ptr().cast_mut().cast();
                tensor.bytes = content.len() as u32;
            }
            let mut costs = vec![0u8; size.blocks().texels() * ready.search.choices()];
            ready.output.data = costs.as_mut_ptr().cast();
            ready.output.bytes = costs.len() as u32;
            let code = unsafe {
                ask!(
                    self.session.interface,
                    GRAPH_EXECUTE,
                    fn(Handle, *const Tensor, u32, *mut Tensor, u32, Handle, Handle),
                    ready.graph,
                    ready.inputs.as_ptr(),
                    2,
                    &mut ready.output,
                    1,
                    null_mut(),
                    null_mut()
                )
            };
            checked(code, "not run").map(|()| costs)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn the_structures_are_those_of_qualcomm() {
        assert_eq!(size_of::<Scale>(), 40);
        assert_eq!(size_of::<Tensor>(), 144);
        let first = offset_of!(Tensor, id);
        let offsets = [
            offset_of!(Tensor, name),
            offset_of!(Tensor, kind),
            offset_of!(Tensor, number),
            offset_of!(Tensor, scale),
            offset_of!(Tensor, rank),
            offset_of!(Tensor, dimensions),
            offset_of!(Tensor, memory),
            offset_of!(Tensor, data),
        ];
        assert_eq!(first, 8);
        assert_eq!(
            offsets.map(|offset| offset - first),
            [8, 16, 24, 32, 72, 80, 88, 96]
        );
        assert_eq!(
            (size_of::<Parameter>(), offset_of!(Parameter, value)),
            (160, 16)
        );
        assert_eq!(size_of::<Operation>(), 80);
        let _ = (
            INPUT,
            OUTPUT,
            INSIDE,
            CONSTANT,
            U8,
            I8,
            U32,
            Scale::NONE,
            Scale::of(1.0),
        );
    }
}
