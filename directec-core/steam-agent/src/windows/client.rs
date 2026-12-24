// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::system::Module;
use alloc::ffi::CString;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ffi::{c_char, c_void, CStr};
use core::mem::{size_of, transmute_copy};
use core::ptr::null_mut;
use directec_steam_agent::names::{is_a, Functions, Library};
use directec_steam_agent::saves::{Differing, Keep};

const ENGINE: &CStr = c"CLIENTENGINE_INTERFACE_VERSION005";
const USER: usize = 8;
const UTILS: usize = 14;
const APPS: usize = 17;
const SAVES: usize = 24;
const MANAGER: usize = 43;

const STARTED: i32 = 1_270_027;
const STARTED_SIZE: usize = 8 + 4 + 512;
const INSTALLED: u32 = 1 << 2;
const GAMES: i32 = 1;
const RUNNING: u32 = 1 << 13;

const FROM_CLOUD: (i32, u64) = (1, 2);
const TO_CLOUD: (i32, u64) = (2, 4);
const DIFFERING: i32 = 7;

type Object = *mut c_void;

#[repr(C)]
struct Message {
    user: i32,
    kind: i32,
    content: *const u8,
    size: i32,
}

pub struct News {
    pub kind: i32,
    pub content: Vec<u8>,
}

impl News {
    pub fn number(&self) -> i32 {
        let bytes = self.content.first_chunk::<4>();
        bytes.map_or(0, |bytes| i32::from_le_bytes(*bytes))
    }
}

struct Loaded {
    base: u64,
    size: u32,
}

impl Library for Loaded {
    fn base(&self) -> u64 {
        self.base
    }

    fn copy(&self, at: u32, into: &mut [u8]) -> bool {
        let end = at as u64 + into.len() as u64;
        if end > self.size.into() {
            return false;
        }
        for (offset, byte) in into.iter_mut().enumerate() {
            let place = (self.base + u64::from(at)) as *const u8;
            *byte = unsafe { place.add(offset).read_volatile() };
        }
        true
    }
}

struct Asked<'a> {
    object: Object,
    table: u32,
    library: &'a Loaded,
    functions: &'a Functions,
}

impl Asked<'_> {
    fn function(&self, name: &str) -> Result<*const c_void, String> {
        let slot = self.functions.find(self.library, self.table, name);
        let slot = slot.ok_or_else(|| format!("has no {name}"))?;
        Ok(unsafe { *(*self.object.cast::<*const *const c_void>()).add(slot) })
    }
}

macro_rules! methods {
    ($($object:ident { $($field:ident: $name:literal ($($argument:ty),*) $(-> $result:ty)?;)* })*) => {
        struct Methods {
            $($($field: unsafe extern "system" fn(Object $(, $argument)*) $(-> $result)?,)*)*
        }

        impl Methods {
            fn find($($object: &Asked),*) -> Result<Self, String> {
                Ok(Self {
                    $($($field: {
                        let found = $object.function($name)?;
                        unsafe { transmute_copy::<*const c_void, _>(&found) }
                    },)*)*
                })
            }
        }
    };
}

methods! {
    user {
        log_on: "LogOn" (u64) -> i32;
        log_off: "LogOff" ();
        is_logged_on: "BLoggedOn" () -> u8;
        is_connected: "BConnected" () -> u8;
        set_token: "SetLoginToken" (*const c_char, *const c_char);
        set_account: "SetAccountNameForCachedCredentialLogin" (*const c_char, u8) -> i32;
        log_on_offline: "LogOnOffline" (u8) -> i32;
        owns: "BIsSubscribedApp" (u32) -> u8;
        set_choice: "SetConfigInt" (i32, *const c_char, i32) -> u8;
        choice: "GetConfigInt" (i32, *const c_char, *mut i32) -> u8;
        forget_choice: "DeleteConfigKey" (i32, *const c_char) -> u8;
    }
    utils {
        set_offline: "SetOfflineMode" (u8);
        is_done: "IsAPICallCompleted" (u64, *mut u8) -> u8;
        result: "GetAPICallResult" (u64, *mut u8, i32, i32, *mut u8) -> u8;
    }
    apps {
        ask_details: "RequestAppInfoUpdate" (*const u32, i32) -> u8;
    }
    manager {
        launch: "LaunchApp" (*const u64, u32, u32, *const c_char) -> u64;
        shut_down: "ShutdownApp" (u32, u8) -> u8;
        state: "GetAppInstallState" (u32) -> u32;
    }
    saves {
        has_cloud: "IsCloudEnabledForAccount" () -> u8;
        uses_cloud: "IsCloudEnabledForApp" (u32) -> u8;
        sync: "SynchronizeApp" (u32, i32, u64) -> u8;
        is_syncing: "IsAppSyncInProgress" (u32) -> u8;
        sync_state: "GetRemoteStorageSyncState" (u32) -> i32;
        changed_at: "GetConflictingFileTimestamps" (u32, *mut u32, *mut u32) -> u8;
        keep_here: "ResolveSyncConflict" (u32, u8) -> u8;
    }
}

struct Objects {
    user: Object,
    utils: Object,
    apps: Object,
    manager: Object,
    saves: Object,
}

type NextMessage = unsafe extern "system" fn(i32, *mut Message) -> u8;
type FreeMessage = unsafe extern "system" fn(i32);
type Release = unsafe extern "system" fn(i32, i32);
type ReleasePipe = unsafe extern "system" fn(i32) -> u8;

pub struct Client {
    methods: Methods,
    objects: Objects,
    pipe: i32,
    user: i32,
    next: NextMessage,
    free: FreeMessage,
    release: Release,
    release_pipe: ReleasePipe,
}

pub struct Choice {
    name: CString,
    before: Option<i32>,
}

pub enum Start {
    Going,
    Done,
    Refused(i32),
}

impl Client {
    pub fn open(path: &str) -> Result<Self, String> {
        const MISSING: &str = "is not the expected one";
        let module = Module::load(path).ok_or("does not start")?;
        let find = |name| module.function(name).ok_or(MISSING);
        unsafe {
            let create: unsafe extern "system" fn(*const c_char, *mut i32) -> Object =
                transmute_copy(&find(c"CreateInterface")?);
            let create_user: unsafe extern "system" fn(*mut i32) -> i32 =
                transmute_copy(&find(c"Steam_CreateGlobalUser")?);
            let engine = create(ENGINE.as_ptr(), null_mut());
            if engine.is_null() {
                return Err(MISSING.into());
            }
            let mut pipe = 0;
            let user = create_user(&mut pipe);
            if user == 0 || pipe == 0 {
                return Err("gives no user".into());
            }

            let base = module.base();
            let header = u64::from((base as *const u32).byte_add(0x3c).read());
            let size = ((base + header) as *const u32).byte_add(24 + 56).read();
            let library = Loaded { base, size };
            let functions = Functions::read(&library).ok_or(MISSING)?;
            let ask = |object: Object, kind: &str| {
                if object.is_null() {
                    return Err(MISSING);
                }
                let table = (object.cast::<u64>().read()).wrapping_sub(base);
                let table = u32::try_from(table).map_err(|_| MISSING)?;
                if !is_a(&library, table, kind) {
                    return Err(MISSING);
                }
                Ok(Asked {
                    object,
                    table,
                    library: &library,
                    functions: &functions,
                })
            };
            let table = engine.cast::<*const *const c_void>().read();
            let of_user = |slot: usize| {
                let give: unsafe extern "system" fn(Object, i32, i32) -> Object =
                    transmute_copy(&*table.add(slot));
                give(engine, user, pipe)
            };
            let give: unsafe extern "system" fn(Object, i32) -> Object =
                transmute_copy(&*table.add(UTILS));
            let about_user = ask(of_user(USER), "IClientUserMap")?;
            let utils = ask(give(engine, pipe), "IClientUtilsMap")?;
            let apps = ask(of_user(APPS), "IClientAppsMap")?;
            let manager = ask(of_user(MANAGER), "IClientAppManagerMap")?;
            let saves = ask(of_user(SAVES), "IClientRemoteStorageMap")?;
            Ok(Self {
                methods: Methods::find(&about_user, &utils, &apps, &manager, &saves)?,
                objects: Objects {
                    user: about_user.object,
                    utils: utils.object,
                    apps: apps.object,
                    manager: manager.object,
                    saves: saves.object,
                },
                pipe,
                user,
                next: transmute_copy(&find(c"Steam_BGetCallback")?),
                free: transmute_copy(&find(c"Steam_FreeLastCallback")?),
                release: transmute_copy(&find(c"Steam_ReleaseUser")?),
                release_pipe: transmute_copy(&find(c"Steam_BReleaseSteamPipe")?),
            })
        }
    }

    pub fn news(&self) -> Vec<News> {
        let mut all = Vec::new();
        let mut message = Message {
            user: 0,
            kind: 0,
            content: core::ptr::null(),
            size: 0,
        };
        unsafe {
            while (self.next)(self.pipe, &mut message) != 0 {
                let size = usize::try_from(message.size).unwrap_or(0);
                let mut content = vec![0; size];
                if !message.content.is_null() {
                    message.content.copy_to(content.as_mut_ptr(), size);
                }
                (self.free)(self.pipe);
                all.push(News {
                    kind: message.kind,
                    content,
                });
            }
        }
        all
    }

    pub fn sign_in(&self, id: u64, account: &CString, token: &CString) -> i32 {
        unsafe {
            (self.methods.set_offline)(self.objects.utils, 0);
            (self.methods.set_token)(self.objects.user, token.as_ptr(), account.as_ptr());
            (self.methods.log_on)(self.objects.user, id)
        }
    }

    pub fn sign_in_offline(&self, account: &CString) -> i32 {
        unsafe {
            (self.methods.set_offline)(self.objects.utils, 1);
            (self.methods.set_account)(self.objects.user, account.as_ptr(), 1);
            (self.methods.log_on_offline)(self.objects.user, 1)
        }
    }

    pub fn is_signed_in(&self) -> bool {
        unsafe { (self.methods.is_logged_on)(self.objects.user) != 0 }
    }

    pub fn is_connected(&self) -> bool {
        unsafe { (self.methods.is_connected)(self.objects.user) != 0 }
    }

    pub fn owns(&self, app: u32) -> bool {
        unsafe { (self.methods.owns)(self.objects.user, app) != 0 }
    }

    pub fn ask_details(&self, app: u32) {
        unsafe { (self.methods.ask_details)(self.objects.apps, &app, 1) };
    }

    fn state(&self, app: u32) -> u32 {
        unsafe { (self.methods.state)(self.objects.manager, app) }
    }

    pub fn is_installed(&self, app: u32) -> bool {
        self.state(app) & INSTALLED != 0
    }

    pub fn is_running(&self, app: u32) -> bool {
        self.state(app) & RUNNING != 0
    }

    pub fn stay_out(&self, app: u32) -> Vec<Choice> {
        let names = ["OverlayAppEnable", "UseSteamControllerConfig"];
        let names = names.map(|name| CString::new(format!(r"{app}\{name}")));
        (names.into_iter().flatten())
            .map(|name| {
                let mut before = 0;
                let is_known = unsafe {
                    let is_known =
                        (self.methods.choice)(self.objects.user, GAMES, name.as_ptr(), &mut before);
                    (self.methods.set_choice)(self.objects.user, GAMES, name.as_ptr(), 0);
                    is_known != 0
                };
                let before = is_known.then_some(before);
                Choice { name, before }
            })
            .collect()
    }

    pub fn give_back(&self, choices: &[Choice]) {
        for choice in choices {
            let name = choice.name.as_ptr();
            unsafe {
                match choice.before {
                    Some(value) => (self.methods.set_choice)(self.objects.user, GAMES, name, value),
                    None => (self.methods.forget_choice)(self.objects.user, GAMES, name),
                }
            };
        }
    }

    pub fn uses_cloud(&self, app: u32) -> bool {
        unsafe {
            (self.methods.has_cloud)(self.objects.saves) != 0
                && (self.methods.uses_cloud)(self.objects.saves, app) != 0
        }
    }

    pub fn bring_saves(&self, app: u32) -> bool {
        self.sync(app, FROM_CLOUD)
    }

    pub fn send_saves(&self, app: u32) -> bool {
        self.sync(app, TO_CLOUD)
    }

    fn sync(&self, app: u32, (way, moment): (i32, u64)) -> bool {
        unsafe { (self.methods.sync)(self.objects.saves, app, way, moment) != 0 }
    }

    pub fn saves_state(&self, app: u32) -> i32 {
        unsafe { (self.methods.sync_state)(self.objects.saves, app) }
    }

    pub fn differing_saves(&self, app: u32) -> Option<Differing> {
        if self.saves_state(app) != DIFFERING {
            return None;
        }
        let mut times = Differing::default();
        unsafe {
            (self.methods.changed_at)(self.objects.saves, app, &mut times.here, &mut times.cloud)
        };
        Some(times)
    }

    pub fn keep(&self, app: u32, keep: Keep) -> bool {
        let is_here = u8::from(keep == Keep::Here);
        unsafe { (self.methods.keep_here)(self.objects.saves, app, is_here) != 0 }
    }

    pub fn is_syncing(&self, app: u32) -> bool {
        unsafe { (self.methods.is_syncing)(self.objects.saves, app) != 0 }
    }

    pub fn launch(&self, app: u32, option: u32, arguments: &CString) -> u64 {
        let game = u64::from(app);
        unsafe { (self.methods.launch)(self.objects.manager, &game, option, 0, arguments.as_ptr()) }
    }

    pub fn started(&self, call: u64) -> Start {
        let mut has_failed = 0;
        let mut result = vec![0; STARTED_SIZE];
        let size = STARTED_SIZE as i32;
        let is_read = unsafe {
            if (self.methods.is_done)(self.objects.utils, call, &mut has_failed) == 0 {
                return Start::Going;
            }
            let into = result.as_mut_ptr();
            (self.methods.result)(
                self.objects.utils,
                call,
                into,
                size,
                STARTED,
                &mut has_failed,
            )
        };
        if is_read == 0 || has_failed != 0 {
            return Start::Refused(-1);
        }
        match i32::from_le_bytes([result[8], result[9], result[10], result[11]]) {
            0 => Start::Done,
            error => Start::Refused(error),
        }
    }

    pub fn shut_down(&self, app: u32) {
        unsafe { (self.methods.shut_down)(self.objects.manager, app, 0) };
    }

    pub fn close(self) {
        unsafe {
            (self.methods.log_off)(self.objects.user);
            (self.release)(self.pipe, self.user);
            (self.release_pipe)(self.pipe);
        }
    }
}

const _: () = assert!(size_of::<Message>() == 24);
