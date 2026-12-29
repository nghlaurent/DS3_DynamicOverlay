//! A bounded single background reload; no game memory access in worker threads.
use std::thread::{self,JoinHandle};

pub(crate) struct Worker<T>{handle:Option<JoinHandle<T>>}
impl<T:Send+'static> Worker<T>{
    pub fn spawn(name:&str,work:impl FnOnce()->T+Send+'static)->Result<Self,String>{
        thread::Builder::new().name(name.into()).spawn(work)
            .map(|handle|Self{handle:Some(handle)}).map_err(|e|e.to_string())
    }
    pub fn finished(&self)->bool{self.handle.as_ref().is_some_and(|h|h.is_finished())}
    pub fn finish(mut self)->Result<T,String>{
        self.handle.take().ok_or("Worker already consumed")?.join().map_err(|_|"Reload worker failed".into())
    }
}
impl<T> Drop for Worker<T>{
    fn drop(&mut self){if let Some(h)=self.handle.take(){let _=h.join();}}
}
