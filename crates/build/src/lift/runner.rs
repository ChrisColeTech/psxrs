use std::collections::BTreeSet;
use std::fmt::Write;

use super::model::LiftError;
use relinker::{ImportResolution, NativeManifest};
use translator::DecodedFunction;
const HOST_BASE: u64 = 0x7fff_0000_0000_0000;
/// For probes that hook `lx_trace_dispatch` to see every dispatch: the trace state is stored as 3
/// for "off", which the table's inline test (`!=1`) does not skip and the hook still ignores.
#[cfg(test)]
pub const EVERY_DISPATCH: (&str, &str) = (
    "InterlockedExchange(&lx_dispatch_trace,value?2:1)",
    "InterlockedExchange(&lx_dispatch_trace,value?2:3)",
);
pub fn function_table(
    functions: &[DecodedFunction],
    points: &BTreeSet<u64>,
    manifest: &NativeManifest,
) -> String {
    let mut starts: Vec<_> = functions.iter().map(|function| function.start).collect();
    starts.sort_unstable();
    starts.dedup();
    let hosts = host_imports(manifest);
    let mut out = String::from("#include \"psxrs_cpu.h\"\n");
    for start in &starts {
        let _ = writeln!(out, "void f_{start:x}(Cpu *c);");
    }
    out.push_str(
        "void lx_dynamic_dispatch(Cpu*c);\nvoid lx_trace_dispatch(Cpu*c);\nextern volatile long lx_dispatch_trace;\n\
         void lx_dispatch(Cpu*c){if(__builtin_expect(lx_dispatch_trace!=1,0))lx_trace_dispatch(c);switch(c->rip){\n",
    );
    for start in starts {
        let _ = writeln!(out, "case 0x{start:x}ull:LX_TAIL return f_{start:x}(c);");
    }
    for (index, _) in hosts.iter().enumerate() {
        let address = HOST_BASE + index as u64;
        let _ = writeln!(
            out,
            "case 0x{address:x}ull:lx_host_import(c,{index});return;"
        );
    }
    out.push_str("default:LX_TAIL return lx_dynamic_dispatch(c);}}\n");
    out + &translator::emit_unwind(&translator::resume_owners(functions, points))
}
#[cfg(windows)]
pub fn source(manifest: &NativeManifest, entry: u64) -> Result<String, LiftError> {
    let hosts = host_imports(manifest);
    let mut out = String::from(super::runner_c::HEADER);
    let _ = writeln!(
        out,
        "#define LX_DATA_SIZE {:#x}ull\n#define LX_DATA_NAME {:#x}ull",
        super::runner_c::LX_DATA_SIZE,
        super::runner_c::LX_DATA_NAME
    );
    out.push_str(&super::runtime::runner_guest(manifest.runtime.guest));
    out.push_str(super::runner_unwind_c::UNWIND);
    out.push_str(super::runner_image_c::IMAGE);
    out.push_str(super::runner_c::fault::FAULT);
    out.push_str(super::runner_c::halt::HALT);
    out.push_str(super::runner_transport_c::TRANSPORT);
    write_modules(&mut out, manifest);
    write_tls(&mut out, manifest);
    write_imports(&mut out, manifest, &hosts);
    write_hosts(&mut out, &hosts);
    super::runner_data_c::write_host_data(&mut out)?;
    let boundary = manifest.runtime.boundary.as_ref();
    let address = boundary.map_or(0, |value| value.address);
    let callsite = boundary.map_or(0, |value| value.callsite);
    let _ = writeln!(out, "static const uint64_t inits[]={{");
    for initializer in &manifest.runtime.initializers {
        let _ = writeln!(out, "0x{initializer:x}ull,");
    }
    let _ = writeln!(out, "0}};");
    let _ = writeln!(
        out,
        "int main(void){{Cpu c;cpu_start(&c);set_root();if(reserve_guest())return 2;if(load_modules())return 3;if(bind_imports())return 4;\
         if(start_protocol())return 5;if(setup_tls(&c,1))return 6;if(!commit_guest(LX_STACK,{stack},PAGE_READWRITE))return 7;\
         c.memory_base=(uint64_t)(uintptr_t)guest_base;c.memory_size=LX_GUEST_BOUND;c.stack_base=LX_STACK;\
         ThreadContext main_context={{1,&c}};if(!TlsSetValue(context_slot,&main_context))return 8;threads[1].cpu=&c;c.stack_size={stack};c.gpr[4]=c.stack_base+c.stack_size-16;\
         int continuing=getenv(\"PSXRS_X5_CONTINUE\")!=0;c.boundary_address=continuing?0:0x{address:x}ull;\
         c.boundary_callsite=continuing?0:0x{callsite:x}ull;\
         for(size_t i=0;inits[i];i++){{c.gpr[7]=0;c.gpr[6]=0;c.gpr[2]=0;run_at(&c,inits[i]);}}\
         uint64_t params=LX_STACK+0x100;\
         memcpy(guest_base+params,\"eboot.bin\",10);uint64_t argv[4]={{1,params,0,0}};\
         memcpy(guest_base+params+0x20,argv,sizeof(argv));c.gpr[7]=params+0x20;\
         c.gpr[6]=LX_SENTINEL;c.rip=0x{entry:x}ull;\
         uint64_t top=c.gpr[4],back=lx_load(&c,top,8);enter_guest(&c,top,back);\
         InterlockedExchange(&lifecycle_fault,1);\
         output(\"DONE %u %u %llx %llx %llx %u %llx %llx %u\\n\",c.halted,c.boundary_hit,\
         (unsigned long long)c.boundary_address,(unsigned long long)c.boundary_callsite,\
         (unsigned long long)c.unsupported_address,c.unsupported_class,(unsigned long long)c.rip,\
         (unsigned long long)c.dispatch_source,c.dispatch_kind);stop_threads();\
         if(c.halted==1&&c.unsupported_address&&c.unsupported_address<LX_GUEST_SIZE){{fprintf(stderr,\
         \"demand target=%llx source=%llx kind=%u caller=%llx rax=%llx bytes=\",\
         (unsigned long long)c.unsupported_address,(unsigned long long)c.dispatch_source,c.dispatch_kind,\
         (unsigned long long)lx_load(&c,c.gpr[4],8),(unsigned long long)c.gpr[0]);for(int i=0;i<16;i++)\
         fprintf(stderr,\"%02x\",guest_base[c.unsupported_address+i]);fputc('\\n',stderr);}}\
         return c.boundary_address?(c.boundary_hit?0:1):(c.halted?1:0);}}",
        stack = manifest.runtime.main_stack_size
    );
    Ok(out)
}

#[cfg(not(windows))]
pub fn source(manifest: &NativeManifest, entry: u64) -> Result<String, LiftError> {
    super::runner_macos::source(manifest, entry)
}

pub(super) fn write_modules(out: &mut String, manifest: &NativeManifest) {
    out.push_str("static const char*modules[]={");
    for module in &manifest.modules {
        let _ = write!(out, "\"{}\",", module.output.replace('\\', "/"));
    }
    out.push_str("0};\n");
}
pub(super) fn write_tls(out: &mut String, manifest: &NativeManifest) {
    out.push_str("static const Tls tls[]={");
    for tls in manifest
        .modules
        .iter()
        .filter_map(|module| module.tls.as_ref())
    {
        let _ = write!(
            out,
            "{{{},0x{:x}ull,{}, {},{}, {}}},",
            tls.module_id,
            tls.image,
            tls.file_size,
            tls.memory_size,
            tls.alignment,
            tls.offset_from_tcb
        );
    }
    out.push_str("{0}};\n");
    out.push_str("static const uint64_t tls_slots[]={");
    for slot in manifest.modules.iter().filter_map(|module| module.tls_slot) {
        let _ = write!(out, "0x{slot:x}ull,");
    }
    out.push_str("0};\n");
}
pub(super) fn write_imports(out: &mut String, manifest: &NativeManifest, hosts: &[(&str, &str)]) {
    out.push_str("static const Import imports[]={");
    // A late module's data is left as the build made its slot, until the module is loaded.
    let data = |import: &&relinker::ImportPlan| {
        import.resolution == ImportResolution::Deferred && import.symbol_kind != 2
    };
    for import in manifest.imports.iter().filter(|import| !data(import)) {
        let target = if import.resolution == ImportResolution::BundledGuest {
            manifest
                .exports
                .iter()
                .find(|export| export.provides(import))
                .map_or(0, |export| export.address)
        } else if import.symbol_kind == 2 {
            hosts
                .iter()
                .position(|value| *value == (&import.library, &import.nid))
                .map_or(0, |index| HOST_BASE + index as u64)
        } else {
            0
        };
        let _ = write!(
            out,
            "{{0x{:x}ull,0x{target:x}ull,{}ll,\"{}\"}},",
            import.slot, import.addend, import.nid
        );
    }
    out.push_str("{0}};\n");
}
#[cfg(windows)]
pub(super) fn write_hosts(out: &mut String, hosts: &[(&str, &str)]) {
    out.push_str("static const Host hosts[]={");
    for (library, nid) in hosts {
        let _ = write!(out, "{{\"{library}\",\"{nid}\"}},");
    }
    out.push_str("{0}};\n");
}

#[cfg(all(test, windows))]
#[path = "tests/runner.rs"]
mod tests;

pub(super) fn host_imports(manifest: &NativeManifest) -> Vec<(&str, &str)> {
    let mut values: Vec<_> = manifest
        .imports
        .iter()
        .filter(|import| import.resolution != ImportResolution::BundledGuest)
        .filter(|import| import.symbol_kind == 2)
        .map(|import| (import.library.as_str(), import.nid.as_str()))
        .collect();
    values.sort_unstable();
    values.dedup();
    values
}
