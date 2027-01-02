//! The functions the app calls. Their names come from the class `Native` of the app.

use std::{ffi::c_void, path::Path, sync::OnceLock};

use jni::{
    EnvUnowned, JavaVM,
    errors::ThrowRuntimeExAndDefault,
    jni_sig, jni_str,
    objects::{JByteArray, JClass, JObject, JString},
    sys::{jint, jlong},
};

use crate::{Listener, Mobile};

static MOBILE: OnceLock<Mobile> = OnceLock::new();

/// Opens the clips once for the whole process. Returns what went wrong, or an empty text.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_umutkocak_copyard_core_Native_open<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
    dir: JString<'local>,
    model: JString<'local>,
    listener: JObject<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        if MOBILE.get().is_some() {
            return env.new_string("");
        }
        let vm = env.get_java_vm()?;
        // The network library asks the system for its name servers with this. It has to stay for
        // as long as the process runs.
        let context = env.new_global_ref(&context)?;
        // SAFETY: both are valid until the process ends, because the reference is never let go.
        unsafe {
            iroh_dns::install_android_jni_context(vm.get_raw().cast::<c_void>(), context.as_raw().cast())
        };
        std::mem::forget(context);

        let listener = env.new_global_ref(&listener)?;
        let tell: Listener = Box::new(move |what| tell(&vm, listener.as_obj(), what));
        let (dir, model) = (dir.to_string(), model.to_string());
        match Mobile::open(Path::new(&dir), &model, tell) {
            Ok(mobile) => {
                let _ = MOBILE.set(mobile);
                env.new_string("")
            }
            Err(error) => env.new_string(error),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Calls `Listener.onChange` of the app.
fn tell(vm: &JavaVM, listener: &JObject<'_>, what: &str) {
    let told = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        let what = env.new_string(what)?;
        env.call_method(
            listener,
            jni_str!("onChange"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[(&what).into()],
        )?;
        Ok(())
    });
    if let Err(error) = told {
        log::warn!("the app did not hear of a change: {error}");
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_umutkocak_copyard_core_Native_setOffset<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    minutes: jint,
) {
    crate::set_utc_offset(minutes);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_umutkocak_copyard_core_Native_call<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    request: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| -> jni::errors::Result<JString<'local>> {
        let answer = match MOBILE.get() {
            Some(mobile) => mobile.call(&request.to_string()),
            None => r#"{"error":"the clips are not open"}"#.to_owned(),
        };
        env.new_string(answer)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `what` is 0 for the small picture of a clip, 1 for the whole one, 2 for the icon of an app and
/// 3 for the formatted text of a clip. Empty when there is none.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_umutkocak_copyard_core_Native_bytes<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    what: jint,
    id: jlong,
) -> JByteArray<'local> {
    env.with_env(|env| -> jni::errors::Result<JByteArray<'local>> {
        let bytes = MOBILE.get().and_then(|mobile| match what {
            0 => mobile.thumbnail(id),
            1 => mobile.picture(id),
            2 => mobile.icon(id),
            _ => mobile.html(id).map(String::into_bytes),
        });
        env.byte_array_from_slice(&bytes.unwrap_or_default())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Stores a picture as PNG. Returns the number of its clip, or 0.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_umutkocak_copyard_core_Native_addPicture<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    png: JByteArray<'local>,
    key: JString<'local>,
    name: JString<'local>,
) -> jlong {
    env.with_env(|env| -> jni::errors::Result<jlong> {
        let png = env.convert_byte_array(&png)?;
        let (key, name) = (key.to_string(), name.to_string());
        let app = (!key.is_empty()).then_some((key, name));
        Ok(MOBILE.get().and_then(|mobile| mobile.add_picture(png, app)).unwrap_or(0))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_umutkocak_copyard_core_Native_setIcon<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    key: JString<'local>,
    name: JString<'local>,
    png: JByteArray<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let png = env.convert_byte_array(&png)?;
        if let Some(mobile) = MOBILE.get() {
            mobile.set_icon(&key.to_string(), &name.to_string(), &png);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
