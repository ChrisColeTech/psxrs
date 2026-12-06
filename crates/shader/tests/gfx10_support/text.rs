//! Prints a decoded gfx10 instruction the way LLVM does, from the decoded fields alone. Any
//! field that is wrong or missing in the record changes the text.

use shader::gfx10::{
    BufferControl, Control, Dimension, Encoding, ExportTarget, ImageControl, Instruction, Register,
};

use super::operands::{operand, result, sdwa};

fn flags(flags: &[(bool, &str)]) -> String {
    flags
        .iter()
        .filter(|(set, _)| *set)
        .map(|(_, name)| format!(" {name}"))
        .collect()
}

fn buffer(control: &BufferControl) -> String {
    let offset = format!("offset:{}", control.offset);
    flags(&[
        (control.index_enable, "idxen"),
        (control.offset_enable, "offen"),
        (control.offset != 0, &offset),
        (control.globally_coherent, "glc"),
        (control.system_coherent, "slc"),
        (control.device_coherent, "dlc"),
    ])
}

fn image(control: &ImageControl) -> String {
    let dimension = match control.dimension {
        Dimension::D1 => "1D",
        Dimension::D2 => "2D",
        Dimension::D3 => "3D",
        Dimension::Cube => "CUBE",
        Dimension::D1Array => "1D_ARRAY",
        Dimension::D2Array => "2D_ARRAY",
        Dimension::D2Msaa => "2D_MSAA",
        Dimension::D2MsaaArray => "2D_MSAA_ARRAY",
    };
    let mask = control.data_mask;
    format!(" dmask:0x{mask:x} dim:SQ_RSRC_IMG_{dimension}")
        + &flags(&[
            (control.unnormalized, "unorm"),
            (control.globally_coherent, "glc"),
            (control.system_coherent, "slc"),
            (control.device_coherent, "dlc"),
            (control.half_data, "d16"),
        ])
}

fn export(instruction: &Instruction) -> String {
    let Control::Export {
        target,
        enable,
        compressed,
        done,
        valid_mask,
    } = instruction.control
    else {
        panic!("{instruction:?}");
    };
    let target = match target {
        ExportTarget::Color(number) => format!("mrt{number}"),
        ExportTarget::Depth => "mrtz".to_owned(),
        ExportTarget::Null => "null".to_owned(),
        ExportTarget::Position(number) => format!("pos{number}"),
        ExportTarget::Primitive => "prim".to_owned(),
        ExportTarget::Parameter(number) => format!("param{number}"),
    };
    let channels = (0..4).map(|channel| {
        let source = if compressed { channel / 2 } else { channel };
        match enable >> channel & 1 {
            0 => "off".to_owned(),
            _ => operand(&instruction.sources[source]),
        }
    });
    let operands: Vec<String> = std::iter::once(target).chain(channels).collect();
    let flags = flags(&[(done, "done"), (compressed, "compr"), (valid_mask, "vm")]);
    format!("exp {}{flags}", operands.join(", "))
}

/// The SOPP operand: counters for `s_waitcnt` (one at its maximum is not waited for), a
/// message, or the immediate.
fn program(instruction: &Instruction) -> String {
    match (instruction.mnemonic(), instruction.control) {
        (
            "s_waitcnt",
            Control::Wait {
                vector_memory,
                export,
                scalar_memory,
            },
        ) => {
            let vector = format!("vmcnt({vector_memory})");
            let exports = format!("expcnt({export})");
            let scalar = format!("lgkmcnt({scalar_memory})");
            flags(&[
                (vector_memory != 63, &vector),
                (export != 7, &exports),
                (scalar_memory != 63, &scalar),
            ])
        }
        (
            "s_sendmsg",
            Control::Message {
                id: 9,
                operation: 0,
                stream: 0,
            },
        ) => " sendmsg(MSG_GS_ALLOC_REQ)".to_owned(),
        ("s_endpgm" | "s_code_end", Control::Immediate(0)) => String::new(),
        ("s_inst_prefetch", Control::Immediate(value)) => format!(" 0x{value:x}"),
        (_, Control::Immediate(value)) => format!(" {value}"),
        other => panic!("{other:?}"),
    }
}

/// `name:[a,b,...]` with one bit per operand, or nothing when the bits are the default.
fn selects(name: &str, bits: u8, default: u8, count: usize) -> String {
    if bits == default {
        return String::new();
    }
    let each: Vec<String> = (0..count)
        .map(|index| (bits >> index & 1).to_string())
        .collect();
    format!("{name}:[{}]", each.join(","))
}

/// LLVM adds the form's name where an opcode has more than one.
fn suffix(instruction: &Instruction) -> &'static str {
    let single = [
        "v_readfirstlane_b32",
        "v_madmk_f32",
        "v_madak_f32",
        "v_fmaak_f32",
    ];
    match (instruction.encoding, instruction.control) {
        (_, Control::Sdwa(_)) => "_sdwa",
        (Encoding::Vintrp, _) => "_e32",
        (Encoding::Vop1 | Encoding::Vop2 | Encoding::Vopc, _) => {
            if single.contains(&instruction.mnemonic()) {
                ""
            } else {
                "_e32"
            }
        }
        (Encoding::Vop3, _) if (320..384).contains(&instruction.opcode) => "",
        (Encoding::Vop3, _) if instruction.opcode < 512 => "_e64",
        _ => "",
    }
}

pub fn print(instruction: &Instruction) -> String {
    let name = format!("{}{}", instruction.mnemonic(), suffix(instruction));
    match instruction.encoding {
        Encoding::Exp => return export(instruction),
        Encoding::Sopp => return name + &program(instruction),
        _ => {}
    }
    let outputs = instruction.destination.iter().chain(&instruction.carry);
    let mut operands: Vec<String> = outputs.map(operand).collect();
    operands.extend(instruction.sources.iter().map(operand));
    let mut tail = String::new();
    match instruction.control {
        Control::Output {
            output,
            clamp,
            halves,
        } => {
            let count = instruction.sources.len() + 1;
            tail = selects(" op_sel", halves, 0, count) + &result(output, clamp);
        }
        Control::Packed {
            op_sel,
            op_sel_hi,
            neg_lo,
            neg_hi,
            clamp,
        } => {
            let count = instruction.sources.len();
            let mixed = instruction.mnemonic().starts_with("v_fma_mix");
            let default_hi = if mixed { 0 } else { (1 << count) - 1 };
            tail = selects(" op_sel", op_sel, 0, count)
                + &selects(" op_sel_hi", op_sel_hi, default_hi, count)
                + &selects(" neg_lo", neg_lo, 0, count)
                + &selects(" neg_hi", neg_hi, 0, count)
                + if clamp { " clamp" } else { "" };
        }
        Control::Sdwa(control) => {
            let first = operands.len() - instruction.sources.len();
            for (text, sign) in operands[first..].iter_mut().zip(control.sign) {
                if sign {
                    *text = format!("sext({text})");
                }
            }
            tail = sdwa(&control);
        }
        Control::Interpolate { attribute, channel } => {
            let channel = ["x", "y", "z", "w"][usize::from(channel)];
            operands.push(format!("attr{attribute}.{channel}"));
        }
        Control::ScalarMemory {
            offset,
            globally_coherent,
            device_coherent,
        } => {
            let null = instruction.sources[1].register == Register::Null;
            if null && offset != 0 {
                operands.pop();
                operands.push(format!("0x{offset:x}"));
            } else if offset != 0 {
                tail = format!(" offset:0x{offset:x}");
            }
            tail += &flags(&[(globally_coherent, "glc"), (device_coherent, "dlc")]);
        }
        Control::Buffer(control) => {
            if !control.index_enable && !control.offset_enable {
                operands.insert(1, "off".to_owned());
            }
            tail = buffer(&control);
        }
        Control::Image(control) => {
            if control.non_sequential {
                // The data register comes first in both directions.
                let count = usize::from(control.addresses);
                let list = operands[1..=count].join(", ");
                operands.splice(1..=count, [format!("[{list}]")]);
            }
            tail = image(&control);
        }
        _ => {}
    }
    format!("{name} {}{tail}", operands.join(", "))
}
