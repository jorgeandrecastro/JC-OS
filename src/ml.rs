use spin::Mutex;

#[derive(Clone, Copy)]
pub struct TinyModel {
    pub w: [i8; 4],
    pub b: [i16; 4],
    pub out_scale: i16,
    pub loaded: bool,
    pub name: [u8; 16],
    pub name_len: usize,
}

impl TinyModel {
    pub const fn default_model() -> Self {
        Self { w: [3, -2, 1, 4], b: [0, 5, -3, 2], out_scale: 16, loaded: false, name: [0; 16], name_len: 0 }
    }
}

static MODEL: Mutex<TinyModel> = Mutex::new(TinyModel::default_model());

pub fn get() -> TinyModel { *MODEL.lock() }

pub fn set_default() {
    *MODEL.lock() = TinyModel::default_model();
}

pub fn load_from_fs(path: &str, uid: u32) -> Result<TinyModel, &'static str> {
    let bytes = crate::fs::FS.lock().read_file_bytes(path, uid)?;
    // format v1 (13 bytes): [w0..w3 i8][b0..b3 i16le][out_scale i16le]
    if bytes.len() < 13 { return Err("Model too small (need 13 bytes)"); }
    let mut m = TinyModel::default_model();
    for i in 0..4 { m.w[i] = bytes[i] as i8; }
    for i in 0..4 {
        let off = 4 + i * 2;
        m.b[i] = i16::from_le_bytes([bytes[off], bytes[off + 1]]);
    }
    let s = i16::from_le_bytes([bytes[12], bytes.get(13).copied().unwrap_or(0)]);
    m.out_scale = if s == 0 { 16 } else { s };
    m.loaded = true;
    let name = path.as_bytes();
    let n = name.len().min(16);
    m.name[..n].copy_from_slice(&name[..n]);
    m.name_len = n;
    *MODEL.lock() = m;
    Ok(m)
}

pub fn infer(sensor: i32, setpoint: i32) -> i32 {
    let m = get();
    let x0 = sensor.clamp(-128, 127) as i8;
    let x1 = setpoint.clamp(-128, 127) as i8;
    let ins = [x0, x1, x0, x1];
    let mut acc: i32 = 0;
    let mut i = 0;
    while i < 4 {
        let mut v = (m.w[i] as i32) * (ins[i] as i32) + (m.b[i] as i32);
        if v < 0 { v = 0; }
        acc += v;
        i += 1;
    }
    (acc * 3 - 10) / (m.out_scale as i32)
}

pub fn name_str(m: &TinyModel) -> &str {
    if m.name_len == 0 { "builtin" } else { core::str::from_utf8(&m.name[..m.name_len]).unwrap_or("model") }
}
