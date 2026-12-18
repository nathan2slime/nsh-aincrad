use crate::media::DetectionError;
use jni::{
    JavaVM,
    objects::{JObject, JString, JValue},
};

pub(super) fn call(
    class_name: &str,
    method: &str,
    interval: Option<i64>,
) -> Result<String, DetectionError> {
    let run = || -> Result<String, Box<dyn std::error::Error>> {
        let context = ndk_context::android_context();
        // NSH owns both pointers for the lifetime of the process.
        let vm = unsafe { JavaVM::from_raw(context.vm().cast())? };
        let mut env = vm.attach_current_thread()?;
        let app = unsafe { JObject::from_raw(context.context().cast()) };
        let result = (|| -> jni::errors::Result<String> {
            // FindClass on an attached native thread cannot locate application classes.
            let loader = env
                .call_method(&app, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
                .l()?;
            let name = env.new_string(class_name)?;
            let class = env
                .call_method(
                    &loader,
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let class = jni::objects::JClass::from(class);
            let value = if let Some(interval) = interval {
                env.call_static_method(
                    class,
                    method,
                    "(Landroid/content/Context;J)Ljava/lang/String;",
                    &[JValue::Object(&app), JValue::Long(interval)],
                )?
            } else {
                env.call_static_method(
                    class,
                    method,
                    "(Landroid/content/Context;)Ljava/lang/String;",
                    &[JValue::Object(&app)],
                )?
            };
            let value: JString = value.l()?.into();
            Ok(env.get_string(&value)?.into())
        })();
        if result.is_err() {
            let _ = env.exception_clear();
        }
        Ok(result?)
    };
    run().map_err(|e| DetectionError::new("Android media detection", None, e))
}
