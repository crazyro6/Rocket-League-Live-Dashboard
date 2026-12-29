// La demo para la web: se le pasa un JSON y devuelve otro. `alloc` reserva dónde escribirlo, y
// `call` devuelve la dirección (los 32 bits altos) y el largo (los bajos) de la respuesta.
use crate::demo::{Answer, Demo, Request};
use std::cell::RefCell;

thread_local! {
  static DEMO: RefCell<Option<Demo>> = const { RefCell::new(None) };
  static ANSWER: RefCell<String> = const { RefCell::new(String::new()) };
}

#[unsafe(no_mangle)]
extern "C" fn alloc(len: usize) -> *mut u8 {
  Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

// `ptr` y `len` son los de un `alloc`, que aquí se libera.
#[unsafe(no_mangle)]
unsafe extern "C" fn call(ptr: *mut u8, len: usize, now: f64) -> u64 {
  let request = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
  let answer: Result<Answer, String> = DEMO.with_borrow_mut(|demo| {
    let request: Request = serde_json::from_slice(&request).map_err(|e| e.to_string())?;
    Demo::call(demo, request, now as i64)
  });
  ANSWER.with_borrow_mut(|text| {
    *text = serde_json::to_string(&answer).unwrap_or_default(); // { Ok } o { Err }
    (text.as_ptr() as u64) << 32 | text.len() as u64
  })
}
