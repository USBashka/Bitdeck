use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

static OUTPUT_EPOCH: AtomicU64 = AtomicU64::new(1);

pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 128;

pub fn rgb(index: u8) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 16] = [
        [12, 16, 27],
        [187, 242, 101],
        [92, 207, 250],
        [255, 190, 86],
        [169, 135, 255],
        [255, 118, 115],
        [229, 239, 248],
        [55, 84, 153],
        [75, 221, 193],
        [112, 82, 205],
        [232, 122, 194],
        [83, 101, 125],
        [32, 90, 99],
        [52, 48, 100],
        [210, 183, 255],
        [171, 224, 245],
    ];
    if let Some(color) = PALETTE.get(index as usize) {
        return *color;
    }
    let value = u16::from(index);
    [
        ((value >> 5) * 255 / 7) as u8,
        (((value >> 2) & 7) * 255 / 7) as u8,
        ((value & 3) * 85) as u8,
    ]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Ready,
    Waiting,
    Halted,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompileError {
    pub offset: usize,
    pub message: &'static str,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message)
    }
}

impl std::error::Error for CompileError {}

struct Instruction {
    op: u8,
    offset: usize,
    jump: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InstructionInfo {
    pub number: usize,
    pub symbol: char,
    pub offset: usize,
}

pub struct Machine {
    program: Vec<Instruction>,
    pc: usize,
    last_pc: Option<usize>,
    frame_number: u64,
    back_buffer: Option<Vec<u8>>,
    ram: Box<[i16]>,
    input: VecDeque<u8>,
    utf8: [u8; 4],
    utf8_len: usize,
    state: Status,
    output_epoch: u64,
    pub ptr: i16,
    pub steps: u64,
    pub pixels: Vec<u8>,
    pub output: String,
}

impl Machine {
    pub fn new(source: &str) -> Result<Self, CompileError> {
        let mut program = Vec::<Instruction>::new();
        let mut brackets = Vec::new();
        for (offset, op) in source.bytes().enumerate() {
            if !b"><+-.,[]".contains(&op) {
                continue;
            }
            let position = program.len();
            let mut jump = 0;
            match op {
                b'[' => brackets.push(position),
                b']' => {
                    let start = brackets.pop().ok_or(CompileError {
                        offset,
                        message: "Лишняя закрывающая скобка",
                    })?;
                    program[start].jump = position + 1;
                    jump = start + 1;
                }
                _ => {}
            }
            program.push(Instruction { op, offset, jump });
        }
        if let Some(start) = brackets.pop() {
            return Err(CompileError {
                offset: program[start].offset,
                message: "Не закрыта открывающая скобка",
            });
        }
        let state = if program.is_empty() {
            Status::Halted
        } else {
            Status::Ready
        };
        Ok(Self {
            program,
            pc: 0,
            last_pc: None,
            frame_number: 0,
            back_buffer: None,
            ram: vec![0; 65536].into_boxed_slice(),
            input: VecDeque::new(),
            utf8: [0; 4],
            utf8_len: 0,
            state,
            output_epoch: OUTPUT_EPOCH.fetch_add(1, Ordering::Relaxed),
            ptr: 0,
            steps: 0,
            pixels: vec![0; WIDTH * HEIGHT],
            output: String::new(),
        })
    }

    pub fn status(&self) -> Status {
        self.state
    }

    pub fn output_epoch(&self) -> u64 {
        self.output_epoch
    }

    pub fn pc_offset(&self) -> Option<usize> {
        self.program.get(self.pc).map(|op| op.offset)
    }

    pub fn current_instruction(&self) -> Option<InstructionInfo> {
        let index = if self.state == Status::Halted {
            self.last_pc?
        } else {
            self.pc
        };
        let op = &self.program[index];
        Some(InstructionInfo {
            number: index + 1,
            symbol: char::from(op.op),
            offset: op.offset,
        })
    }

    fn working_pixels(&self) -> &[u8] {
        self.back_buffer.as_deref().unwrap_or(&self.pixels)
    }

    fn working_pixels_mut(&mut self) -> &mut [u8] {
        self.back_buffer.as_deref_mut().unwrap_or(&mut self.pixels)
    }

    fn present(&mut self) {
        if let Some(back_buffer) = &self.back_buffer {
            self.pixels.copy_from_slice(back_buffer);
        } else {
            self.back_buffer = Some(self.pixels.clone());
        }
        self.frame_number = self.frame_number.wrapping_add(1);
    }

    pub fn push_input(&mut self, text: &str) {
        self.input.extend(text.bytes());
        if !text.is_empty() && self.state == Status::Waiting {
            self.state = Status::Ready;
        }
    }

    fn pixel_at_cursor(&self) -> usize {
        let x = self.ram[(-1i16) as u16 as usize].rem_euclid(WIDTH as i16);
        let y = self.ram[(-2i16) as u16 as usize].rem_euclid(HEIGHT as i16);
        y as usize * WIDTH + x as usize
    }

    pub fn cell(&self, addr: i16) -> i16 {
        match addr {
            -4 | -6 | -7 | -9 | -11 => 0,
            -8 => self.input.len().min(127) as i16,
            -10 => i16::from(self.working_pixels()[self.pixel_at_cursor()] as i8),
            -16639..=-256 => {
                i16::from(self.working_pixels()[(-256 - i32::from(addr)) as usize] as i8)
            }
            _ => self.ram[addr as u16 as usize],
        }
    }

    fn emit(&mut self, byte: u8) {
        self.utf8[self.utf8_len] = byte;
        self.utf8_len += 1;
        loop {
            let bytes = &self.utf8[..self.utf8_len];
            match std::str::from_utf8(bytes) {
                Ok(text) => {
                    self.output.push_str(text);
                    self.utf8_len = 0;
                    break;
                }
                Err(error) => {
                    let Some(invalid_len) = error.error_len() else {
                        break;
                    };
                    // Pending bytes always begin at a single scalar boundary.
                    self.output.push(char::REPLACEMENT_CHARACTER);
                    self.utf8.copy_within(invalid_len..self.utf8_len, 0);
                    self.utf8_len -= invalid_len;
                }
            }
        }
    }

    fn store(&mut self, addr: i16, value: i8) {
        match addr {
            -4 if value != 0 => {
                let at = self.pixel_at_cursor();
                let color = self.cell(-3) as u8;
                self.working_pixels_mut()[at] = color;
            }
            -6 if value != 0 => self.emit(self.cell(-5) as u8),
            -7 if value != 0 => {
                let byte = self
                    .input
                    .pop_front()
                    .expect("input availability checked by step");
                self.ram[(-5i16) as u16 as usize] = i16::from(byte as i8);
            }
            -9 => {
                if value & 1 != 0 {
                    self.working_pixels_mut().fill(0);
                }
                if value & 2 != 0 {
                    self.output.clear();
                    self.utf8_len = 0;
                    self.output_epoch = OUTPUT_EPOCH.fetch_add(1, Ordering::Relaxed);
                }
            }
            -11 if value != 0 => self.present(),
            -11 | -10 | -8 | -7 | -6 | -4 => {}
            -16639..=-256 => {
                self.working_pixels_mut()[(-256 - i32::from(addr)) as usize] = value as u8
            }
            _ => self.ram[addr as u16 as usize] = i16::from(value),
        }
    }

    pub fn step(&mut self) -> Status {
        if self.state != Status::Ready {
            return self.state;
        }
        let instruction = &self.program[self.pc];
        let op = instruction.op;
        let mut next = self.pc + 1;
        match op {
            b'>' => self.ptr = self.ptr.wrapping_add(1),
            b'<' => self.ptr = self.ptr.wrapping_sub(1),
            b'+' | b'-' | b',' => {
                let current = self.cell(self.ptr) as i8;
                let value = match op {
                    b'+' => current.wrapping_add(1),
                    b'-' => current.wrapping_sub(1),
                    _ => self.input.front().copied().unwrap_or(0) as i8,
                };
                let needed = usize::from(op == b',') + usize::from(self.ptr == -7 && value != 0);
                if self.input.len() < needed {
                    self.state = Status::Waiting;
                    return self.state;
                }
                if op == b',' {
                    self.input.pop_front();
                }
                self.store(self.ptr, value);
            }
            b'.' => self.emit(self.cell(self.ptr) as u8),
            b'[' if self.cell(self.ptr) == 0 => next = instruction.jump,
            b']' if self.cell(self.ptr) != 0 => next = instruction.jump,
            _ => {}
        }
        self.last_pc = Some(self.pc);
        self.pc = next;
        self.steps = self.steps.saturating_add(1);
        if self.pc == self.program.len() {
            if self.utf8_len != 0 {
                self.output.push(char::REPLACEMENT_CHARACTER);
                self.utf8_len = 0;
            }
            self.state = Status::Halted;
        }
        self.state
    }

    pub fn run(&mut self, budget: usize) -> Status {
        let frame = self.frame_number;
        for _ in 0..budget {
            if self.step() != Status::Ready || self.frame_number != frame {
                break;
            }
        }
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_and_addresses_wrap_separately() {
        let mut vm = Machine::new(&("+".repeat(128) + "-><")).unwrap();
        vm.run(128);
        assert_eq!(vm.cell(0), -128);
        vm.step();
        assert_eq!(vm.cell(0), 127);
        vm.ptr = i16::MAX;
        vm.step();
        assert_eq!(vm.ptr, i16::MIN);
        vm.step();
        assert_eq!(vm.ptr, i16::MAX);
    }

    #[test]
    fn loops_ignore_unicode_comments_and_report_byte_offsets() {
        let mut vm = Machine::new("Ё +++[>++[>+<-]<-]").unwrap();
        assert_eq!(vm.pc_offset(), Some(3));
        assert_eq!(vm.run(1000), Status::Halted);
        assert_eq!(vm.cell(2), 6);
        assert_eq!(vm.pc_offset(), None);
        assert_eq!(Machine::new("Ё ]").err().unwrap().offset, 3);
        assert_eq!(Machine::new("Ё [ []").err().unwrap().offset, 3);
        assert_eq!(Machine::new("[]").unwrap().run(1), Status::Halted);
        let mut infinite = Machine::new("+[]").unwrap();
        assert_eq!(infinite.run(300), Status::Ready);
        assert_eq!(infinite.steps, 300);
    }

    #[test]
    fn utf8_echo_resumes_at_the_blocked_instruction() {
        let text = "Ёж🚀";
        let mut vm = Machine::new(&",.".repeat(text.len())).unwrap();
        assert_eq!(vm.run(100), Status::Waiting);
        assert_eq!((vm.pc_offset(), vm.steps), (Some(0), 0));
        vm.push_input("Ё");
        assert_eq!(vm.run(100), Status::Waiting);
        assert_eq!(vm.output, "Ё");
        vm.push_input("ж🚀");
        assert_eq!(vm.run(100), Status::Halted);
        assert_eq!(vm.output, text);
    }

    #[test]
    fn malformed_and_truncated_utf8_preserve_following_characters() {
        let mut vm = Machine::new("+").unwrap();
        let input = [0xe2, b'x', 0xed, 0xa0, 0x80, 0xc3, 0x99, 0xf0, 0x9f];
        for byte in input {
            vm.emit(byte)
        }
        vm.step();
        assert_eq!(vm.output, String::from_utf8_lossy(&input));
    }

    #[test]
    fn graphics_ports_and_video_ram_agree() {
        let mut vm = Machine::new("<++<+<++++<+").unwrap();
        vm.run(100);
        let at = 128 + 2;
        assert_eq!(vm.pixels[at], 4);
        assert_eq!(vm.cell(-256 - at as i16), 4);
        assert_eq!(vm.cell(-10), 4);
        assert_eq!(vm.cell(-4), 0);
        vm.store(-256 - at as i16, -1);
        assert_eq!(vm.cell(-10), -1);
        vm.store(-16639, 3);
        assert_eq!(vm.pixels[WIDTH * HEIGHT - 1], 3);
        vm.store(-9, 1);
        assert!(vm.pixels.iter().all(|color| *color == 0));
    }

    #[test]
    fn text_ports_support_waiting_and_shared_decoder() {
        let mut vm = Machine::new("<<<<<<<+>+<+>>.").unwrap();
        assert_eq!(vm.run(100), Status::Waiting);
        assert_eq!(vm.pc_offset(), Some(7));
        vm.push_input("ё");
        assert_eq!(vm.cell(-8), 2);
        assert_eq!(vm.run(100), Status::Halted);
        assert_eq!(vm.cell(-8), 0);
        assert_eq!(vm.output, "ё");
        vm.store(-9, 2);
        assert!(vm.output.is_empty());
    }

    #[test]
    fn comma_to_input_trigger_retries_atomically() {
        let mut vm = Machine::new("<<<<<<<,>>.").unwrap();
        vm.push_input("1");
        assert_eq!(vm.run(100), Status::Waiting);
        assert_eq!((vm.cell(-8), vm.steps), (1, 7));
        vm.push_input("Q");
        assert_eq!(vm.run(100), Status::Halted);
        assert_eq!(vm.output, "Q");
    }

    #[test]
    fn instruction_info_reports_next_or_last_executed_command() {
        let mut vm = Machine::new("Ё + [ - ] [ > ]").unwrap();
        assert_eq!(
            vm.current_instruction(),
            Some(InstructionInfo {
                number: 1,
                symbol: '+',
                offset: 3
            })
        );
        vm.run(4);
        let expected = Some(InstructionInfo {
            number: 5,
            symbol: '[',
            offset: 11,
        });
        assert_eq!(vm.current_instruction(), expected);
        vm.step();
        assert_eq!(vm.status(), Status::Halted);
        assert_eq!(vm.current_instruction(), expected);
        assert_eq!(Machine::new("текст").unwrap().current_instruction(), None);
    }

    #[test]
    fn present_publishes_all_pixel_writes_and_yields_even_with_budget_left() {
        let mut vm = Machine::new("<<<<<<<<<<<+>>+<<+").unwrap();
        vm.store(-256, 8);
        vm.run(100);
        assert_eq!(vm.cell(-11), 0);
        assert_eq!(vm.ptr, -11);
        assert_eq!(vm.pc_offset(), Some(12));
        vm.step();
        vm.step();
        vm.step();
        assert_eq!(vm.cell(-9), 0);
        assert_eq!(vm.cell(-256), 0);
        assert_eq!(vm.cell(-10), 0);
        assert_eq!(vm.pixels[0], 8);
        vm.store(-3, 6);
        vm.store(-4, 1);
        assert_eq!(vm.cell(-10), 6);
        assert_eq!(vm.pixels[0], 8);
        assert_eq!(vm.run(100), Status::Halted);
        assert_eq!(vm.pixels[0], 6);
    }
}
