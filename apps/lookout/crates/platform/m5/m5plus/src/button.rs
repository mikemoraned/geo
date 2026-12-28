use std::io;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;

use esp_idf_svc::hal::delay::FreeRtos;
use esp_idf_svc::hal::gpio::{Input, PinDriver};
use esp_idf_svc::sys::{
    tskTaskControlBlock, uxTaskGetStackHighWaterMark, xTaskGetCurrentTaskHandle,
};
use m5_core::button::{Button, Contact, Press};

const STACK_BYTES: usize = 4096;
const POLL_MS: u32 = 10;

static TASK: AtomicPtr<tskTaskControlBlock> = AtomicPtr::new(ptr::null_mut());

pub fn watch(pin: PinDriver<'static, Input>) -> io::Result<Receiver<Press>> {
    let (pressed, presses) = mpsc::channel();
    thread::Builder::new()
        .name("button".to_string())
        .stack_size(STACK_BYTES)
        .spawn(move || poll(&pin, &pressed))?;
    Ok(presses)
}

pub fn stack_unused() -> Option<u32> {
    let task = TASK.load(Ordering::Acquire);
    if task.is_null() {
        return None;
    }
    // Safe: the handle is cleared before its task ends, and this reads FreeRTOS's own
    // bookkeeping without touching it.
    Some(unsafe { uxTaskGetStackHighWaterMark(task) })
}

fn poll(pin: &PinDriver<'static, Input>, pressed: &Sender<Press>) {
    // Safe: it only names the calling task.
    TASK.store(unsafe { xTaskGetCurrentTaskHandle() }, Ordering::Release);
    let mut button = Button::new();
    loop {
        let contact = if pin.is_low() {
            Contact::Held
        } else {
            Contact::Released
        };
        if let Some(press) = button.read(contact, Instant::now()) {
            if pressed.send(press).is_err() {
                TASK.store(ptr::null_mut(), Ordering::Release);
                log::error!("the button stops: nothing receives its presses");
                return;
            }
        }
        FreeRtos::delay_ms(POLL_MS);
    }
}
