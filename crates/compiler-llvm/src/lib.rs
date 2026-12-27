//! Native code generation for the mini compiler's SSA IR.

use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::{env, fs, process::Command};

use compiler_core::ir::{IR, Op, ValueId};
use compiler_core::verifier;
use inkwell::OptimizationLevel;
use inkwell::builder::BuilderError;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::targets::{
    CodeModel, FileType, InitializationConfig, RelocMode, Target, TargetMachine,
};
use inkwell::values::IntValue;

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
) -> Result<(), BuilderError> {
    let i32_type = context.i32_type();
    let i64_type = context.i64_type();
    let main = module.add_function("main", i32_type.fn_type(&[], false), None);
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(main, "entry"));

    let ptr = context.ptr_type(Default::default());
    let printf = module.add_function("printf", i32_type.fn_type(&[ptr.into()], true), None);
    let format = builder
        .build_global_string_ptr("%lld\n", "format")?
        .as_pointer_value();

    // The verifier guarantees definition before use. DCE can leave gaps in the IDs.
    let mut values = HashMap::<ValueId, IntValue>::new();
    for inst in &ir.instructions {
        let value = match inst.op {
            Op::Const(n) => i64_type.const_int(n as u64, true),
            // Plain LLVM add/mul wrap like the interpreter, without nsw/nuw flags.
            Op::Add(a, b) => builder.build_int_add(values[&a], values[&b], "add")?,
            Op::Mul(a, b) => builder.build_int_mul(values[&a], values[&b], "mul")?,
            Op::Print(id) => {
                builder.build_call(printf, &[format.into(), values[&id].into()], "")?;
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
    let executable = dir.path().join("program");
    fs::write(&object_path, object)?;

    let cc = env::var_os("CC").unwrap_or_else(|| "cc".into());
    let result = Command::new(&cc)
        .arg(&object_path)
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
