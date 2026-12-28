use alloc::string::String;
use core::sync::atomic::{AtomicU64, Ordering};
use spin::Mutex;
use x86_64::instructions::{interrupts as cpu_irq, port::Port};

use crate::{interrupts, println, serial_println, shell};

const MAX_TASKS: usize = 8;
pub const TICKS_PER_SECOND: u64 = 100;
static TICKS: AtomicU64 = AtomicU64::new(0);
static SCHEDULER: Mutex<Scheduler> = Mutex::new(Scheduler {
    tasks: [const { None }; MAX_TASKS],
    cursor: 0,
    next_pid: 1,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Ready,
    Running,
    Waiting,
    Sleeping,
}

pub struct TaskContext {
    pub task_id: usize,
    pub tick: u64,
    next: TaskState,
    deadline: u64,
}

impl TaskContext {
    pub fn wait_for_input(&mut self) {
        self.next = TaskState::Waiting;
    }

    pub fn sleep_ticks(&mut self, ticks: u64) {
        self.deadline = self.tick.saturating_add(ticks);
        self.next = TaskState::Sleeping;
    }
}

type TaskFn = fn(&mut TaskContext);

pub struct TaskInfo {
    pub id: usize,
    pub name: String,
    pub state: TaskState,
    pub runs: u64,
}

struct Task {
    info: TaskInfo,
    func: TaskFn,
    deadline: u64,
}

struct Scheduler {
    tasks: [Option<Task>; MAX_TASKS],
    cursor: usize,
    next_pid: usize,
}

impl Scheduler {
    fn insert(&mut self, name: &str, func: TaskFn) -> Option<usize> {
        let slot = self.tasks.iter_mut().find(|slot| slot.is_none())?;
        let id = self.next_pid;
        self.next_pid = id.checked_add(1)?;
        *slot = Some(Task {
            info: TaskInfo {
                id,
                name: name.into(),
                state: TaskState::Ready,
                runs: 0,
            },
            func,
            deadline: 0,
        });
        Some(id)
    }

    fn dispatch(&mut self, tick: u64, input: bool) -> Option<(usize, TaskFn, TaskContext)> {
        for offset in 0..MAX_TASKS {
            let index = (self.cursor + offset) % MAX_TASKS;
            let Some(task) = &mut self.tasks[index] else {
                continue;
            };
            let runnable = match task.info.state {
                TaskState::Ready => true,
                TaskState::Waiting => input,
                TaskState::Sleeping => tick >= task.deadline,
                TaskState::Running => false,
            };
            if runnable {
                self.cursor = (index + 1) % MAX_TASKS;
                task.info.state = TaskState::Running;
                task.info.runs += 1;
                return Some((
                    index,
                    task.func,
                    TaskContext {
                        task_id: task.info.id,
                        tick,
                        next: TaskState::Ready,
                        deadline: 0,
                    },
                ));
            }
        }
        None
    }
}

pub fn init() {
    // PIT channel 0, low/high divisor bytes, periodic rate generator.
    let divisor = (1_193_182 / TICKS_PER_SECOND) as u16;
    unsafe {
        Port::<u8>::new(0x43).write(0x34);
        let mut channel = Port::<u8>::new(0x40);
        channel.write(divisor as u8);
        channel.write((divisor >> 8) as u8);
    }
    SCHEDULER
        .lock()
        .insert("shell", shell::task)
        .expect("missing shell slot");
    serial_println!("[OK] scheduler: PIT {} Hz, shell pid 1", TICKS_PER_SECOND);
    println!("[OK] scheduler ready");
}

pub fn uptime_ticks() -> u64 {
    TICKS.load(Ordering::Relaxed)
}

pub fn on_timer_tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

pub fn snapshot_tasks(mut visit: impl FnMut(&TaskInfo)) {
    let sched = SCHEDULER.lock();
    for task in sched.tasks.iter().flatten() {
        visit(&task.info);
    }
}

pub fn kill_task(id: usize) -> bool {
    // PID 1 owns the console. Never remove a task during its dispatch.
    let mut sched = SCHEDULER.lock();
    for slot in &mut sched.tasks {
        if let Some(task) = slot {
            if id != 1 && task.info.id == id && task.info.state != TaskState::Running {
                *slot = None;
                return true;
            }
        }
    }
    false
}

pub fn spawn_task(name: &str) -> Option<usize> {
    SCHEDULER
        .lock()
        .insert(name, |ctx| ctx.sleep_ticks(TICKS_PER_SECOND))
}

pub fn run() -> ! {
    loop {
        // Keep the readiness check and STI/HLT atomic with respect to IRQs.
        cpu_irq::disable();
        let prepared = SCHEDULER
            .lock()
            .dispatch(uptime_ticks(), interrupts::input_pending());
        let Some((index, func, mut ctx)) = prepared else {
            cpu_irq::enable_and_hlt();
            continue;
        };
        cpu_irq::enable();
        func(&mut ctx);
        let mut sched = SCHEDULER.lock();
        let task = sched.tasks[index].as_mut().expect("running task removed");
        task.info.state = ctx.next;
        task.deadline = ctx.deadline;
    }
}
