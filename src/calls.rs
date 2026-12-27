//! a function of the title's own run by itself, on copies of the few pages of memory it needs and w/o a system around it
use recomp_abi::{Code, Context, Host, Library, EXIT_SVC, EXIT_UNWIND, NOTHING_HELD, NO_TICKS, TRAIL};
use std::collections::BTreeMap;
use zakuro_cpu::{Bus, Cpu};

pub const PAGE: usize = 4096;
pub type Page = Box<[u8; PAGE]>;
/// where nothing of the title's is: its stack, and an address no code starts at to come back to
const STACK: u32 = 0x0E00_0000;
const HOME: u32 = 0x0D00_0000;
const STEPS: i32 = 400_000_000;

pub struct Calls<'a> {
    library: &'a Library,
    pages: BTreeMap<u32, Page>,
    table: Vec<*mut u8>,
    /// gives a page that isn't there yet, where there's a whole system to ask
    source: Option<&'a mut dyn FnMut(u32, &mut [u8])>,
    /// each page asked for, as it came
    pub asked: BTreeMap<u32, Page>,
    trouble: Option<String>,
    left: bool,
}

/// # Safety
///
/// `ctx` has to be the one `Calls::call` made
unsafe fn calls<'a>(ctx: *mut Context) -> &'a mut Calls<'a> {
    &mut *((*ctx).user as *mut Calls)
}

macro_rules! access {
    ($read:ident, $write:ident, $kind:ty) => {
        unsafe extern "C" fn $read(ctx: *mut Context, address: u32) -> $kind {
            let mut bytes = [0u8; size_of::<$kind>()];
            for (n, byte) in bytes.iter_mut().enumerate() {
                let at = address.wrapping_add(n as u32);
                *byte = *calls(ctx).page(at).add(at as usize % PAGE);
            }
            <$kind>::from_le_bytes(bytes)
        }

        unsafe extern "C" fn $write(ctx: *mut Context, address: u32, value: $kind) {
            for (n, byte) in value.to_le_bytes().into_iter().enumerate() {
                let at = address.wrapping_add(n as u32);
                *calls(ctx).page(at).add(at as usize % PAGE) = byte;
            }
        }
    };
}
access!(read8, write8, u8);
access!(read16, write16, u16);
access!(read32, write32, u32);

/// an instruction the code leaves to the interpreter, the loop in `call` takes it
unsafe extern "C" fn interpret(ctx: *mut Context, address: u32, _opcode: u32) {
    (*ctx).r[15] = address;
    calls(ctx).left = true;
    (*ctx).exit = EXIT_UNWIND;
}

unsafe extern "C" fn lookup(ctx: *mut Context, address: u32) -> Option<Code> {
    calls(ctx).library.lookup(address)
}

unsafe extern "C" fn svc(ctx: *mut Context, number: u32) {
    calls(ctx).wrong(format!("chamada {number:x} em {:x}", (*ctx).r[15]));
    (*ctx).exit = EXIT_SVC;
}

impl Bus for Calls<'_> {
    fn read8(&mut self, at: u32) -> u8 {
        // SAFETY: a whole page is there
        unsafe { *self.page(at).add(at as usize % PAGE) }
    }

    fn read16(&mut self, at: u32) -> u16 {
        u16::from_le_bytes([self.read8(at), self.read8(at + 1)])
    }

    fn read32(&mut self, at: u32) -> u32 {
        self.read16(at) as u32 | (self.read16(at + 2) as u32) << 16
    }

    fn write8(&mut self, at: u32, value: u8) {
        // SAFETY: a whole page is there
        unsafe { *self.page(at).add(at as usize % PAGE) = value }
    }

    fn write16(&mut self, at: u32, value: u16) {
        self.write(at, &value.to_le_bytes());
    }

    fn write32(&mut self, at: u32, value: u32) {
        self.write(at, &value.to_le_bytes());
    }
}

static HOST: Host = Host { read8, read16, read32, write8, write16, write32, interpret, lookup, svc };

impl<'a> Calls<'a> {
    pub fn new(library: &'a Library, pages: impl IntoIterator<Item = (u32, Page)>, source: Option<&'a mut dyn FnMut(u32, &mut [u8])>) -> Calls<'a> {
        let mut made = Calls { library, pages: BTreeMap::new(), table: vec![std::ptr::null_mut(); 1 << 20], source, asked: BTreeMap::new(), trouble: None, left: false };
        for (number, page) in pages {
            made.put(number, page);
        }
        for n in 1..=32 {
            made.put(STACK / PAGE as u32 - n, Box::new([0; PAGE]));
        }
        made
    }

    fn put(&mut self, number: u32, page: Page) {
        let page = self.pages.entry(number).insert_entry(page).into_mut();
        self.table[number as usize] = page.as_mut_ptr();
    }

    fn wrong(&mut self, what: String) {
        self.trouble.get_or_insert(what);
    }

    fn page(&mut self, address: u32) -> *mut u8 {
        let number = address / PAGE as u32;
        if self.table[number as usize].is_null() {
            let mut page: Page = Box::new([0; PAGE]);
            match &mut self.source {
                Some(source) => {
                    source(number * PAGE as u32, &mut page[..]);
                    self.asked.insert(number, page.clone());
                }
                None => self.wrong(format!("memoria {address:x}")),
            }
            self.put(number, page);
        }
        self.table[number as usize]
    }

    pub fn read(&mut self, address: u32, out: &mut [u8]) {
        for (n, byte) in out.iter_mut().enumerate() {
            let at = address + n as u32;
            // SAFETY: a whole page is there
            *byte = unsafe { *self.page(at).add(at as usize % PAGE) };
        }
    }

    pub fn write(&mut self, address: u32, bytes: &[u8]) {
        for (n, byte) in bytes.iter().enumerate() {
            let at = address + n as u32;
            // SAFETY: a whole page is there
            unsafe { *self.page(at).add(at as usize % PAGE) = *byte };
        }
    }

    /// what the function gives back
    pub fn call(&mut self, address: u32, arguments: &[u32]) -> Result<u32, String> {
        let mut cpu = Cpu::new();
        cpu.vfp.fpscr = 0x0300_0000;
        let mut r = [0u32; 16];
        r[..arguments.len()].copy_from_slice(arguments);
        (r[13], r[14], r[15]) = (STACK - 0x100, HOME, address & !1);
        let mut ctx = Context {
            r,
            n: 0,
            z: 0,
            c: 0,
            v: 0,
            q: 0,
            thumb: (address & 1) as u8,
            ge: 0,
            exclusive: 0,
            budget: STEPS,
            exit: 0,
            svc: 0,
            depth: 0,
            exclusive_address: 0,
            tls: HOME - 0x10000,
            read_pages: self.table.as_ptr(),
            write_pages: self.table.as_ptr(),
            vfp: (&raw mut cpu.vfp.regs).cast(),
            fpscr: &raw mut cpu.vfp.fpscr,
            host: &HOST,
            user: std::ptr::null_mut(),
            stack_limit: 0,
            tick_end: 0,
            tick_last: 0,
            tick_floor: i32::MAX,
            tick_cost: 0,
            tick_at: NO_TICKS,
            ticks: 0,
            wait_at: NO_TICKS,
            release_at: NO_TICKS,
            held: 0,
            holding: 0,
            held_floor: NOTHING_HELD,
            done: 0,
            trail: [0; TRAIL],
        };
        ctx.user = (self as *mut Calls).cast();
        self.trouble = None;
        while ctx.r[15] != HOME {
            match self.library.lookup(ctx.r[15] | ctx.thumb as u32) {
                Some(code) if !std::mem::take(&mut self.left) => {
                    (ctx.exit, ctx.depth) = (0, 0);
                    ctx.stack_limit = recomp_abi::stack_limit();
                    // SAFETY: the library's own code on a context as it wants it, `user` is this
                    unsafe { code(&mut ctx) };
                }
                _ => {
                    self.left = false;
                    cpu.regs = ctx.r;
                    (cpu.cpsr.n, cpu.cpsr.z, cpu.cpsr.c, cpu.cpsr.v) = (ctx.n != 0, ctx.z != 0, ctx.c != 0, ctx.v != 0);
                    (cpu.cpsr.q, cpu.cpsr.ge, cpu.cpsr.thumb) = (ctx.q != 0, ctx.ge, ctx.thumb != 0);
                    cpu.exclusive_addr = (ctx.exclusive != 0).then_some(ctx.exclusive_address);
                    if let Some(exit) = cpu.step(self) {
                        return Err(format!("{exit:?} em {:x}", ctx.r[15]));
                    }
                    ctx.r = cpu.regs;
                    (ctx.n, ctx.z, ctx.c, ctx.v) = (cpu.cpsr.n as u8, cpu.cpsr.z as u8, cpu.cpsr.c as u8, cpu.cpsr.v as u8);
                    (ctx.q, ctx.ge, ctx.thumb) = (cpu.cpsr.q as u8, cpu.cpsr.ge, cpu.cpsr.thumb as u8);
                    (ctx.exclusive, ctx.exclusive_address) = (cpu.exclusive_addr.is_some() as u8, cpu.exclusive_addr.unwrap_or(0));
                    ctx.budget -= 1;
                }
            }
            if let Some(trouble) = self.trouble.take() {
                return Err(format!("{trouble}, volta {:x}", ctx.r[14]));
            }
            if ctx.budget <= 0 {
                return Err("nao termina".into());
            }
        }
        Ok(ctx.r[0])
    }
}
