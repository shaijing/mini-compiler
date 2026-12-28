//! Native code generation for the mini compiler's SSA IR.

use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::{env, fs, process::Command};

use compiler_core::ir::{IR, Op, ValueId};
use compiler_core::verifier;
use inkwell::OptimizationLevel;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::targets::{
    CodeModel, FileType, InitializationConfig, RelocMode, Target, TargetMachine,
};
use inkwell::values::IntValue;

// Embed the runtime so the installed compiler needs no separate runtime files.
const RUNTIME: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/runtime.o"));

/// Compile optimized or unoptimized IR into a host executable. Each print writes
/// one signed decimal integer followed by a newline to standard output.
pub fn compile_executable(ir: &IR, output: impl AsRef<Path>) -> Result<(), Box<dyn Error>> {
    verifier::verify(ir)?;
    Target::initialize_native(&InitializationConfig::default())?;
    let triple = TargetMachine::get_default_triple();
    let machine = Target::from_triple(&triple)?
        .create_target_machine(
            &triple,
            "generic",
            "",
            OptimizationLevel::Default,
            RelocMode::PIC,
            CodeModel::Default,
        )
        .ok_or("could not create the native LLVM target machine")?;

    let context = Context::create();
    let module = context.create_module("mini");
    module.set_triple(&triple);
    module.set_data_layout(&machine.get_target_data().get_data_layout());
    build_main(&context, &module, ir)?;
    module.verify()?;

    let object = machine.write_to_memory_buffer(&module, FileType::Object)?;
    link(object.as_slice(), output.as_ref())
}

fn build_main<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    ir: &IR,
) -> Result<(), Box<dyn Error>> {
    let i32_type = context.i32_type();
    let i64_type = context.i64_type();
    let main = module.add_function("main", i32_type.fn_type(&[], false), None);
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(main, "entry"));

    let print_type = context.void_type().fn_type(&[i64_type.into()], false);
    let print = module.add_function("mini_print", print_type, None);
    let input = module.add_function("mini_input", i64_type.fn_type(&[], false), None);
    let div_type = i64_type.fn_type(&[i64_type.into(), i64_type.into()], false);
    let div = module.add_function("mini_div", div_type, None);

    // The verifier guarantees definition before use. DCE can leave gaps in the IDs.
    let mut values = HashMap::<ValueId, IntValue>::new();
    for inst in &ir.instructions {
        let value = match inst.op {
            Op::Const(n) => i64_type.const_int(n as u64, true),
            Op::Input => builder
                .build_call(input, &[], "input")?
                .try_as_basic_value()
                .unwrap_basic()
                .into_int_value(),
            // Plain LLVM add/mul wrap like the interpreter, without nsw/nuw flags.
            Op::Add(a, b) => builder.build_int_add(values[&a], values[&b], "add")?,
            Op::Mul(a, b) => builder.build_int_mul(values[&a], values[&b], "mul")?,
            // Never emit sdiv for zero or the overflowing i64::MIN / -1 case.
            Op::Div(a, b) => match values[&b].get_sign_extended_constant() {
                Some(0) => return Err("division by zero".into()),
                Some(-1) => builder.build_int_neg(values[&a], "neg")?,
                Some(_) => builder.build_int_signed_div(values[&a], values[&b], "div")?,
                None => builder
                    .build_call(div, &[values[&a].into(), values[&b].into()], "div")?
                    .try_as_basic_value()
                    .unwrap_basic()
                    .into_int_value(),
            },
            Op::Print(id) => {
                builder.build_call(print, &[values[&id].into()], "")?;
                continue;
            }
        };
        values.insert(inst.result.expect("verified SSA result"), value);
    }
    builder.build_return(Some(&i32_type.const_zero()))?;
    Ok(())
}

fn link(object: &[u8], output: &Path) -> Result<(), Box<dyn Error>> {
    // Link beside the destination so a failed link leaves any existing file intact.
    let output = std::path::absolute(output)?;
    let dir = tempfile::tempdir_in(output.parent().ok_or("missing output filename")?)?;
    let object_path = dir.path().join("main.o");
    let runtime_path = dir.path().join("runtime.o");
    let executable = dir.path().join("program");
    fs::write(&object_path, object)?;
    fs::write(&runtime_path, RUNTIME)?;

    let cc = env::var_os("CC").unwrap_or_else(|| "cc".into());
    let mut linker = Command::new(&cc);
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    linker.args(["-nostdlib", "-static", "-Wl,-e,_start", "-Wl,--gc-sections"]);
    let result = linker
        .arg(&object_path)
        .arg(&runtime_path)
        .arg("-o")
        .arg(&executable)
        .output()
        .map_err(|error| format!("failed to run {cc:?}: {error}"))?;
    if !result.status.success() {
        return Err(format!(
            "{cc:?} failed ({}): {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        )
        .into());
    }
    fs::rename(executable, output)?;
    Ok(())
}
