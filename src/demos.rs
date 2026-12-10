pub struct Demo {
    pub name: &'static str,
    pub file: &'static str,
    pub description: &'static str,
    pub source: &'static str,
}

pub const DEMOS: &[Demo] = &[
    Demo {
        name: "Орбита",
        file: "orbit.bf",
        description: "Планета с кольцами и звёздное поле в видеопамяти.",
        source: include_str!("../demos/orbit.bf"),
    },
    Demo {
        name: "Привет, мир",
        file: "hello.bf",
        description: "Кириллица, греческая буква, иероглиф и эмодзи в UTF-8.",
        source: include_str!("../demos/hello.bf"),
    },
    Demo {
        name: "Эхо",
        file: "echo.bf",
        description: "Повторяет введённую строку до перевода строки.",
        source: include_str!("../demos/echo.bf"),
    },
    Demo {
        name: "Осциллограмма",
        file: "wave.bf",
        description: "Четыре периода треугольного сигнала через порты экрана.",
        source: include_str!("../demos/wave.bf"),
    },
    Demo {
        name: "Радар",
        file: "radar.bf",
        description: "Вращающийся луч подсвечивает цели на круговой шкале.",
        source: include_str!("../demos/radar.bf"),
    },
    Demo {
        name: "Эквалайзер",
        file: "equalizer.bf",
        description: "Анимация десяти цветовых полос с индикаторами пиков.",
        source: include_str!("../demos/equalizer.bf"),
    },
    Demo {
        name: "Палитра",
        file: "palette.bf",
        description: "Таблица всех 256 цветов, нарисованная вложенными циклами.",
        source: include_str!("../demos/palette.bf"),
    },
    Demo {
        name: "Умножение",
        file: "multiply.bf",
        description: "Введите две цифры подряд, чтобы получить их произведение.",
        source: include_str!("../demos/multiply.bf"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{Machine, Status};

    #[test]
    fn orbit_renders_the_complete_frame() {
        let mut vm = Machine::new(DEMOS[0].source).unwrap();
        assert_eq!(vm.run(8_000_000), Status::Halted);
        assert_eq!(vm.ptr, 0);
        let frame_hash = vm.pixels.iter().fold(0x811c9dc5u32, |hash, &pixel| {
            (hash ^ u32::from(pixel)).wrapping_mul(0x01000193)
        });
        assert_eq!(frame_hash, 0xd33fbe7f);
    }

    #[test]
    fn greeting_prints_all_unicode_scalars() {
        let mut vm = Machine::new(DEMOS[1].source).unwrap();
        assert_eq!(vm.run(100_000), Status::Halted);
        assert_eq!(vm.output, "Привет, мир!\nλ · 猫 · 🚀\n");
    }

    #[test]
    fn echo_waits_and_finishes_after_a_newline() {
        let mut vm = Machine::new(DEMOS[2].source).unwrap();
        assert_eq!(vm.run(100), Status::Waiting);
        vm.push_input("Ёж 🦔");
        assert_eq!(vm.run(100_000), Status::Waiting);
        vm.push_input("\n");
        assert_eq!(vm.run(100_000), Status::Halted);
        assert_eq!(vm.output, "Ёж 🦔\n");
    }

    #[test]
    fn wave_has_three_pixels_in_each_column() {
        let mut vm = Machine::new(DEMOS[3].source).unwrap();
        assert_eq!(vm.run(100_000), Status::Halted);
        for x in 0..128 {
            assert_eq!(
                vm.pixels[x..]
                    .iter()
                    .step_by(128)
                    .filter(|&&c| c == 8)
                    .count(),
                3
            );
        }
    }

    #[test]
    fn animations_publish_distinct_frames_and_loop_without_drift() {
        for (demo, count) in [(4, 48), (5, 32)] {
            let mut vm = Machine::new(DEMOS[demo].source).unwrap();
            let mut frames = std::collections::HashSet::new();
            let mut original = Vec::new();
            for frame in 0..=count {
                assert_eq!(vm.run(1_000_000), Status::Ready);
                if frame == 0 {
                    original = vm.pixels.clone();
                    assert!(original.iter().filter(|&&c| c != 0).count() > 900);
                }
                if frame == count {
                    assert_eq!(vm.pixels, original);
                } else {
                    assert!(frames.insert(vm.pixels.clone()), "duplicate frame {frame}");
                }
                for _ in 0..2 {
                    assert_eq!(vm.run(1_000_000), Status::Ready);
                    assert!(frames.contains(&vm.pixels));
                }
            }
        }
    }

    #[test]
    fn palette_uses_every_index_in_order() {
        let mut vm = Machine::new(DEMOS[6].source).unwrap();
        assert_eq!(vm.run(2_000_000), Status::Halted);
        for band in 0..256 {
            let x = (band % 16) * 8;
            let y = (band / 16) * 8;
            for row in y..y + 7 {
                assert!(vm.pixels[row * 128 + x..row * 128 + x + 7]
                    .iter()
                    .all(|&p| p == band as u8));
                assert_eq!(vm.pixels[row * 128 + x + 7], 0);
            }
        }
    }

    #[test]
    fn multiply_handles_all_decimal_digits() {
        for a in 0..=9 {
            for b in 0..=9 {
                let mut vm = Machine::new(DEMOS[7].source).unwrap();
                assert_eq!(vm.run(100_000), Status::Waiting);
                vm.push_input(&format!("{a}{b}\n"));
                assert_eq!(vm.run(100_000), Status::Halted);
                assert_eq!(vm.output, format!("Две цифры: {}\n", a * b));
            }
        }
    }
}
