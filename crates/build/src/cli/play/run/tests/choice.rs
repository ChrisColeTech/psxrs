use super::*;
use crate::cli::lift_run::families;
use front::FrontHost;
use os::{Args, Backend, BoundCall, RegistryError, Value};

struct Request(Vec<u8>);
impl Args for Request {
    fn integer(&self, _: usize) -> Option<u64> {
        Some(256)
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn memory_protection(&self, _: u64) -> Result<Option<u32>, RegistryError> {
        Ok(None)
    }
    fn is_mapped(&self, at: u64, n: u64) -> Result<bool, RegistryError> {
        Ok(at + n <= self.0.len() as u64)
    }
    fn read_memory(&self, at: u64, data: &mut [u8]) -> Result<(), RegistryError> {
        let start = at as usize;
        data.copy_from_slice(&self.0[start..start + data.len()]);
        Ok(())
    }
}

fn request() -> Request {
    let mut data = vec![0; 1024];
    let mut icon = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut icon, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0; 4])
            .unwrap();
    }
    for (off, value) in [
        (256, 48u64),
        (300, 0xc0d1_a209),
        (304, 152 | (1 << 32)),
        (312, 1),
        (320, 420),
        (328, 512),
        (512, 0x1000_0000),
        (544, 640),
        (552, 4),
        (648, 768),
        (656, icon.len() as u64),
    ] {
        data[off..off + 8].copy_from_slice(&value.to_le_bytes());
    }
    data[768..768 + icon.len()].copy_from_slice(&icon);
    Request(data)
}

#[test]
fn save_choice_isolated_host_bridge_and_worker_exit() {
    let root = std::env::temp_dir().join(format!("choice-host-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut normal = RunHost::start(&root, &root, true, None).unwrap();
    assert!(!normal.enable_choices());
    let game = root.join("game");
    let test = Arc::new(front::TestRun::open(&game, true, front::Shared::default()).unwrap());
    for quit in [false, true] {
        let mut host = RunHost::start(&root, &root, true, Some(test.clone())).unwrap();
        assert!(host.enable_choices());
        assert!(!host.enable_choices());
        let pad = host.route.pad();
        let mut registry = os::Registry::default();
        let kernel = os::register_kernel_with(&mut registry, 1 << 30, os::silent_audio()).unwrap();
        families::attach_choices(&kernel, pad.clone(), &game);
        let memory = request();
        let call = |library, nid, args: &Request| {
            registry.call_bound(
                &registry.bind(library, nid),
                BoundCall {
                    backend: Backend::Lift,
                    thread: 1,
                    caller: 0,
                    args,
                },
            )
        };
        for (library, nid) in [
            ("libSceCommonDialog", "uoUpLGNkygk"),
            ("libSceSaveDataDialog", "s9e3+YpRnzw"),
        ] {
            assert_eq!(call(library, nid, &memory), Ok(Value::Integer(0)));
        }
        let open = |args: &Request| call("libSceSaveDataDialog", "4tPhsP6FpDI", args);
        let mut bad = request();
        bad.0[768] = 0;
        let error = open(&bad).unwrap_err();
        assert_eq!(error.kind, "sceSaveDataDialogOpen");
        assert_eq!(error.import, "new item icon");
        assert!(host.choice_prompt().is_none());
        assert_eq!(open(&memory), Ok(Value::Integer(0)));
        let prompt = host.choice_prompt().unwrap();
        assert_eq!(prompt.rows, ["New Save"]);
        assert!(prompt.can_cancel);
        assert!(!host.answer_choice(prompt.generation, Some(1)));
        if quit {
            host.quit_requested();
        } else {
            let withdraw = Withdraw(pad);
            std::thread::spawn(move || drop(withdraw)).join().unwrap();
        }
        assert!(host.choice_prompt().is_none());
        assert!(!host.answer_choice(prompt.generation, None));
        assert_eq!(open(&memory).unwrap_err().kind, os::LIFECYCLE_STOP);
        assert!(host.close_ready().unwrap());
    }
    std::fs::create_dir(game.join("savedata")).unwrap();
    let mut existing = RunHost::start(&root, &root, true, Some(test)).unwrap();
    assert!(!existing.enable_choices());
    drop(existing);
    std::fs::remove_dir_all(root).unwrap();
}
