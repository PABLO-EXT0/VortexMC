// Runs on an IO thread in the launcher before the game's NativeActivity exists.
use horizon_client::official_install::{self, InstallStage};
use jni::{JNIEnv, objects::{JClass,JString}, sys::{jint,jlong}};
use std::{path::PathBuf, sync::{Mutex,atomic::Ordering}};

static PROGRESS: Mutex<(i32,u64,u64)> = Mutex::new((0,0,0));

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonSetup_reset(
    _:JNIEnv, _:JClass,
) {
    official_install::VORTEX_CANCEL.store(false,Ordering::Release);
    if let Ok(mut p)=PROGRESS.lock() { *p=(0,0,0); }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonSetup_stop(
    _:JNIEnv, _:JClass,
) {
    official_install::VORTEX_CANCEL.store(true,Ordering::Release);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonSetup_status(
    _:JNIEnv, _:JClass,
) -> jlong {
    let Ok(p)=PROGRESS.lock() else {return 0};
    let fraction=if p.2==0 {0} else {p.1.saturating_mul(10000)/p.2};
    (i64::from(p.0)<<32) | (fraction.min(10000) as i64)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_space_vortexmc_android_HorizonSetup_install(
    mut env:JNIEnv, _:JClass, root:JString, cache:JString,
) -> jint {
    let Ok(root)=env.get_string(&root) else {return -1};
    let Ok(cache)=env.get_string(&cache) else {return -1};
    let home=PathBuf::from(String::from(root));
    let cache=PathBuf::from(String::from(cache));
    if !home.is_absolute() || !cache.is_absolute() || !home.join("engine-data.zip").is_file() {return -1;}
    let worker=std::thread::Builder::new().stack_size(16*1024*1024).spawn(move || {
        official_install::configure_download_cache_dir(cache);
        let result=official_install::install_with_progress(&home,|p| {
            let stage=match p.stage {
                InstallStage::Metadata=>0, InstallStage::Download=>1, InstallStage::Extract=>2,
                InstallStage::WorldData=>3, InstallStage::Controls=>4, InstallStage::Finalize=>5,
            };
            if let Ok(mut slot)=PROGRESS.lock() {
                if stage!=slot.0 || p.done>=slot.1 { *slot=(stage,p.done,p.total); }
            }
        });
        result.is_ok() && official_install::ready(&home)
    });
    if worker.ok().and_then(|h|h.join().ok())==Some(true) {0} else {-2}
}
