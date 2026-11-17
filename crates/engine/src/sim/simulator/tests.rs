// Port of KiCad 10.0.8 qa/tests/spice/test_ngspice_helpers.cpp.

use super::circuit_model::{command_to_sim_type, parse_dc_command, parse_noise_command, parse_pz_command, vector_to_signal};
use super::{SimType, trace, type_to_name};

#[test]
fn command_to_sim_type_cases() {
    let cases = [
        (".op", SimType::Op),
        (".option TEMP=27", SimType::Unknown),
        (".tran 0 1 0.1", SimType::Tran),
        (".tran 0 1 0.1 UIC", SimType::Tran),
        (".ac dec 10 1 10K", SimType::Ac),
        (".ac dec 10 1K 100MEG", SimType::Ac),
        (".ac lin 100 1 100HZ", SimType::Ac),
        (".dc VIN 0.25 5.0 0.25", SimType::Dc),
        (".dc VDS 0 10 .5 VGS 0 5 1", SimType::Dc),
        (".dc VCE 0 10 .25 IB 0 10u 1u", SimType::Dc),
        (".dc RLoad 1k 2k 100", SimType::Dc),
        (".dc TEMP -15 75 5", SimType::Dc),
        (".disto dec 10 1kHz 100MEG", SimType::Disto),
        (".disto dec 10 1kHz 100MEG 0.9", SimType::Disto),
        (".noise v(5) VIN dec 10 1kHz 100MEG", SimType::Noise),
        (".noise v(5,3) V1 oct 8 1.0 1.0e6 1", SimType::Noise),
        (".pz 1 0 3 0 cur pol", SimType::Pz),
        (".pz 2 3 5 0 vol zer", SimType::Pz),
        (".pz 4 1 4 1 cur pz", SimType::Pz),
        (".SENS V(1,OUT)", SimType::Sens),
        (".SENS V(OUT) AC DEC 10 100 100k", SimType::Sens),
        (".SENS I(VTEST)", SimType::Sens),
        (".tf v(5, 3) VIN", SimType::Tf),
        (".tf i(VLOAD) VIN", SimType::Tf),
    ];
    for (command, expected) in cases {
        assert_eq!(command_to_sim_type(command), expected, "{command}");
        assert_eq!(command_to_sim_type(&format!("{command}\n")), expected, "{command} with a newline");
    }
}

#[test]
fn vector_to_signal_cases() {
    let current = |vector: &str, signal: &str| (vector.to_string(), signal.to_string(), trace::CURRENT);
    let voltage = |vector: &str| (vector.to_string(), format!("V({vector})"), trace::VOLTAGE);
    let unknown = |vector: &str| (vector.to_string(), String::new(), trace::UNKNOWN);
    let mut cases = Vec::new();
    for (vector, signal) in [
        ("@c3[i]", "I(C3)"),
        ("@r12[i]", "I(R12)"),
        ("@r7[i]", "I(R7)"),
        ("@l2[i]", "I(L2)"),
        ("@c2[i]", "I(C2)"),
        ("@r6[i]", "I(R6)"),
        ("@r5[i]", "I(R5)"),
        ("@r10[i]", "I(R10)"),
        ("@q3[ie]", "Ie(Q3)"),
        ("@q3[ic]", "Ic(Q3)"),
        ("@q3[ib]", "Ib(Q3)"),
        ("@r11[i]", "I(R11)"),
        ("@r8[i]", "I(R8)"),
        ("@q1[ie]", "Ie(Q1)"),
        ("@q1[ic]", "Ic(Q1)"),
        ("@q1[ib]", "Ib(Q1)"),
        ("@r1[i]", "I(R1)"),
        ("@l1[i]", "I(L1)"),
        ("@c4[i]", "I(C4)"),
        ("@r2[i]", "I(R2)"),
        ("@q2[ig]", "Ig(Q2)"),
        ("@q2[id]", "Id(Q2)"),
        ("@q2[is]", "Is(Q2)"),
        ("@v2[i]", "I(V2)"),
        ("@r9[i]", "I(R9)"),
        ("@c1[i]", "I(C1)"),
        ("@v1[i]", "I(V1)"),
        ("@r3[i]", "I(R3)"),
        ("@r4[i]", "I(R4)"),
    ] {
        cases.push(current(vector, signal));
    }
    for vector in
        ["vout", "net-_q3-pad2_", "net-_q2-pad3_", "net-_q2-pad1_", "net-_q1-pad3_", "net-_l2-pad1_", "net-_c4-pad2_", "net-_c3-pad1_", "net-_c1-pad2_", "/vin", "/vbase", "+12v"]
    {
        cases.push(voltage(vector));
    }
    for vector in ["@m1[cgs]", "@d1[g11]", "@d1[c12]", "@d1[y21]", "@n1[vth0]", "@mn1[gm]", "@m.xmos1.xmos2.m1[vdsat]"] {
        cases.push(unknown(vector));
    }
    for (vector, signal, trace_type) in cases {
        assert_eq!(vector_to_signal(&vector), (trace_type, signal), "{vector}");
    }
}

#[test]
fn type_to_name_cases() {
    let cases = [
        (SimType::Op, "OP", "DC Operating Point"),
        (SimType::Ac, "AC", "Small-Signal Analysis"),
        (SimType::Dc, "DC", "DC Sweep Analysis"),
        (SimType::Tran, "TRAN", "Transient Analysis"),
        (SimType::Noise, "NOISE", "Noise Analysis"),
        (SimType::Pz, "PZ", "Pole-Zero Analysis"),
        (SimType::Tf, "TF", "Transfer Function Analysis"),
        (SimType::Sp, "SP", "S-Parameter Analysis"),
        (SimType::Fft, "FFT", "Frequency Content Analysis"),
        (SimType::Unknown, "Custom", "Custom"),
    ];
    for (sim_type, short, long) in cases {
        assert_eq!(type_to_name(sim_type, true), short);
        assert_eq!(type_to_name(sim_type, false), long);
    }
}

#[test]
fn parse_commands() {
    let (source1, source2) = parse_dc_command(".dc VDS 0 10 .5 VGS 0 5 1").unwrap();
    assert_eq!((source1.source.as_str(), source1.vend.to_double(), source1.vincrement.to_double()), ("VDS", 10.0, 0.5));
    assert_eq!((source2.source.as_str(), source2.vstart.to_double(), source2.vend.to_double()), ("VGS", 0.0, 5.0));
    let (_, none) = parse_dc_command(".dc VIN 0.25 5.0 0.25").unwrap();
    assert!(none.source.is_empty());
    assert!(parse_dc_command(".tran 1u 1m").is_none());

    let pz = parse_pz_command(".pz 1 0 3 0 cur pol").unwrap();
    assert_eq!((pz.input.as_str(), pz.output.as_str(), pz.transfer_function.as_str()), ("1", "3", "cur"));
    assert!(pz.poles && !pz.zeros);

    let noise = parse_noise_command(".noise v(5,3) V1 oct 8 1.0 1.0e6 1").unwrap();
    assert_eq!((noise.output.as_str(), noise.reference.as_str(), noise.source.as_str(), noise.scale.as_str()), ("5", "3", "V1", "oct"));
    assert_eq!((noise.pts.to_double(), noise.f_start.to_double(), noise.f_stop.to_double(), noise.save_all), (8.0, 1.0, 1.0e6, true));
    assert!(parse_noise_command(".noise i(5) V1 dec 10 1 1k").is_none());
}

#[test]
fn query_default_options_are_the_simulator_flags() {
    assert_eq!(super::queries::DEFAULT_OPTIONS.parse::<u32>(), Ok(crate::sch::netlist::spice::OPTION_DEFAULT_FLAGS));
}
