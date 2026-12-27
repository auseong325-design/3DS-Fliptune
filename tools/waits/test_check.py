"""python3 -m unittest discover -s tools/waits"""
import unittest
from pathlib import Path
from check import calls, looks, unknown

TEXT = """00100000 <sys_vblank>:
  100004:\tbl\t100100 <gspWaitForEvent>
  100008:\tbl\t100200 <__wrap_gspWaitForEvent>
00100010 <colour.part.0>:
  100014:\tblne\t100300 <svcWaitSynchronization>
  100018:\tbne\t100014 <colour.part.0+0x4>
00100020 <helper>:
  100024:\tb\t100400 <LightEvent_Wait>
  100028:\tbic\tr0, r0, #1
00100030 <PTMU_GetShellState>:
  100034:\tbl\t100500 <svcSendSyncRequest>
00100040 <HTTPC_Initialize>:
  100044:\tbl\t100500 <svcSendSyncRequest>
"""
RUST = """/// while x.load( is told here only
fn once() { sys::wait(who, 5); }
    pub(crate) unsafe fn spins(&self) {
        while self.busy.load(Acquire) {}
    }
    fn hand_in() {
        loop { core::hint::spin_loop(); }
    }
    fn plays() { bar::pause(m.model, out) }
#[cfg(test)]
mod tests {
    fn sleeps() { sys::pause(1) }
}
"""
C = """/* sys_pause( */
static bool stop(void)
{
    for (int i = 0; i < 10; i++) sys_pause(1000);
}
void set(void) { do { x(); } while (0); }
"""

class Waits(unittest.TestCase):
    def test_only_the_worker_does_the_last_writes_and_main_can_leave(self):
        root = Path(__file__).resolve().parents[2] / "app/src"
        c = (root / "crew.rs").read_text(encoding="utf-8")
        life = (root / "life.rs").read_text(encoding="utf-8")
        worker, main = c.split("pub fn dismiss(self)", 1)
        self.assertNotIn(".finish()", life.split("crew.dismiss()", 1)[1].split("system.close()", 1)[0])
        self.assertLess(worker.index("SAVE.load(Acquire)"), worker.index("worker.finish()"))
        self.assertIn("sys::tick() >= until", worker)
        self.assertNotIn("crash::did_not_end(", main)
        steps = [main.index(s) for s in ("if feeder.is_err()", "SAVE.store(", "self.worker.over(8000)")]
        self.assertEqual(steps, sorted(steps))
        self.assertIn("system.abandon()", life.split("crew.dismiss()", 1)[1])

    def test_pc_link_checks_missing_services_and_returns_handles(self):
        root = Path(__file__).resolve().parents[2]
        text = (root / "link/ctr.c").read_text(encoding="utf-8")
        close = text.split("void ft_net_close(void) {", 1)[1].split("\n}", 1)[0]
        steps = [close.index(x) for x in ("closesocket(tcp)", "closesocket(udp)", "socExit()", "free(pool)", "acExit()")]
        self.assertEqual(steps, sorted(steps))
        rng = text.split("int ft_net_random(", 1)[1]
        self.assertLess(rng.index("sslcInit(0)"), rng.index("svcCloseHandle(__sslc_servhandle)"))
        self.assertLess(rng.index("sslcGenerateRandomData("), rng.index("sslcExit()"))
        self.assertNotIn("acWaitInternetConnection(", text)
        page = (root / "app/src/pc.rs").read_text(encoding="utf-8")
        self.assertEqual(page.count("crate::crash::begins(Who::Worker)"), 2)
        self.assertIn("crate::crash::rests(Who::Worker)", page)

    def test_what_waits_for_ever_is_found(self):
        self.assertEqual(unknown(calls(TEXT.splitlines())), [
            ("HTTPC_Initialize", "svcSendSyncRequest"), ("helper", "LightEvent_Wait"), ("sys_vblank", "gspWaitForEvent")])

    def test_only_the_creator_publishes_the_thread_handle(self):
        text = (Path(__file__).resolve().parents[2] / "app/csrc/sys.c").read_text(encoding="utf-8")
        child = text.split("static void begin(void *p)", 1)[1].split("\n}", 1)[0]
        self.assertNotIn("threadGetHandle", child)
        self.assertLess(child.index("LightEvent_Wait(&me->ready)"), child.index("me->run("))
        parent = text.split("SysThread *sys_thread(", 1)[1].split("\n}", 1)[0]
        order = [parent.index(call) for call in ("LightEvent_Init(&s->ready", "threadCreate(",
                                                  "s->h = threadGetHandle(", "LightEvent_Signal(&s->ready)")]
        self.assertEqual(order, sorted(order))

    def test_ndsp_waits_for_the_handle_instead_of_the_early_finished_flag(self):
        self.assertEqual(unknown([("ndspExit", "svcWaitSynchronization")]), [])
        for call in ("threadJoin", "svcSleepThread"):
            self.assertEqual(unknown([("ndspExit", call)]), [("ndspExit", call)])

    def test_our_own_loops_are_found(self):
        self.assertEqual(looks(RUST, True), {"spins", "hand_in"})
        self.assertEqual(looks(C, False), {"stop"})

if __name__ == "__main__":
    unittest.main()
