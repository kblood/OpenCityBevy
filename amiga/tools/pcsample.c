/* pcsample AFTER PROG args   runs PROG and, from AFTER seconds on, looks 200 times a second where it is: a task above it wakes by the
 *                            timer and reads the program counter that exec has put on PROG's stack. In memory until PROG ends, then
 *                            pcs.txt: `offset hits callers`, offsets from the start of PROG's first code hunk in steps of 16 bytes.
 *                            `hits` are samples there, `callers` samples outside the program (libraries, exec) whose nearest return
 *                            address into the program lies there. Only programs with a first hunk above 1 MB are looked at. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <devices/timer.h>
#include <dos/dosextens.h>
#include <dos/dostags.h>
#include <exec/execbase.h>
#include <proto/dos.h>
#include <proto/exec.h>
#define DEEP 400
#define EVERY 4987
extern struct ExecBase *SysBase;
static volatile LONG stop, done;
static struct Task *mother, *game;
static ULONG code, size, places[DEEP / 2], offset, inside, outside, lost, waits, looks, moved;
static UWORD *hits, *callers;
static LONG after;

/* The process whose command begins with a large hunk. Under Forbid. */
static struct Task *look(struct List *l)
{
    struct Node *n; struct CommandLineInterface *c; ULONG *seg;
    for (n = l->lh_Head; n->ln_Succ; n = n->ln_Succ) {
        if (n->ln_Type != NT_PROCESS || !(c = BADDR(((struct Process *)n)->pr_CLI)) || !c->cli_Module) continue;
        seg = BADDR(c->cli_Module);
        if (seg[-1] > (1 << 20) && seg[-1] < (256 << 20)) { code = (ULONG)(seg + 1); size = seg[-1] - 8; return (struct Task *)n; }
    }
    return 0;
}
static int alive(struct List *l) { struct Node *n; for (n = l->lh_Head; n->ln_Succ; n = n->ln_Succ) if (n == (struct Node *)game) return 1; return 0; }
static ULONG at(UBYTE *p) { return ((ULONG)((UWORD *)p)[0] << 16) | ((UWORD *)p)[1]; }

static void sample(int learn)
{
    UBYTE *sp, *top; ULONG i, pc;
    if (alive(&SysBase->TaskWait)) { waits++; return; }
    if (!alive(&SysBase->TaskReady)) { lost++; return; }
    sp = game->tc_SPReg; top = game->tc_SPUpper;
    if (learn) {
        for (i = 0; i < DEEP; i += 2) if (at(sp + i) - code < size && !(at(sp + i) & 1) && !(*(UWORD *)(sp + i + 4) & 0xffe0)) { places[i / 2]++; break; }
        return;
    }
    pc = at(sp + offset) - code;
    if (*(UWORD *)(sp + offset + 4) & 0xffe0) moved++;
    if (pc < size) { inside++; if (hits[pc >> 4] != 65535) hits[pc >> 4]++; return; }
    outside++;
    for (sp += offset + 66, i = 0; i < 16384 && (top < sp || sp + 4 < top); i += 2, sp += 2) {
        pc = at(sp) - code;
        if (pc < size && !(pc & 1)) { if (callers[pc >> 4] != 65535) callers[pc >> 4]++; return; }
    }
}
static void child(void)
{
    struct MsgPort *port = CreateMsgPort(); struct timerequest *t = (struct timerequest *)CreateIORequest(port, sizeof *t); ULONG i, n = 0;
    if (t && !OpenDevice((STRPTR)"timer.device", UNIT_MICROHZ, (struct IORequest *)t, 0)) {
        while (!stop) {
            t->tr_node.io_Command = TR_ADDREQUEST; t->tr_time.tv_secs = 0; t->tr_time.tv_micro = EVERY;
            if (!game || after * 200 > (LONG)n + 2000) t->tr_time.tv_micro = 50000, n += 10;
            DoIO((struct IORequest *)t);
            Forbid();
            if (!game && !(game = look(&SysBase->TaskReady))) game = look(&SysBase->TaskWait);
            if (game && after * 200 <= (LONG)n + 2000) {
                if (looks < 2000) sample(1);
                else {
                    if (looks == 2000) for (i = 1, offset = 0; i < DEEP / 2; i++) if (places[i] > places[offset / 2]) offset = i * 2;
                    sample(0);
                }
                looks++; n++;
            }
            Permit();
        }
        CloseDevice((struct IORequest *)t);
    }
    if (t) DeleteIORequest((struct IORequest *)t);
    if (port) DeleteMsgPort(port);
    Forbid(); done = 1; Signal(mother, SIGBREAKF_CTRL_F);
}
int main(int argc, char **argv)
{
    static char cmd[600]; int i; LONG rc; FILE *f; ULONG n;
    if (argc < 3) { puts("pcsample AFTER PROG args"); return 20; }
    after = atoi(argv[1]); mother = FindTask(NULL);
    hits = AllocVec(8 << 20, MEMF_ANY | MEMF_CLEAR); callers = AllocVec(8 << 20, MEMF_ANY | MEMF_CLEAR);
    if (!hits || !callers) return 20;                                       /* enough for 64 MB of code */
    for (i = 2; i < argc; i++) { if (strlen(cmd) + strlen(argv[i]) > 590) return 20; if (i > 2) strcat(cmd, " "); strcat(cmd, argv[i]); }
    if (!CreateNewProcTags(NP_Entry, (ULONG)child, NP_StackSize, 16384, NP_Priority, 20, NP_Name, (ULONG)"pcsample", TAG_DONE)) return 20;
    rc = SystemTags((STRPTR)cmd, NP_StackSize, 65536, TAG_DONE);
    stop = 1; while (!done) Wait(SIGBREAKF_CTRL_F);
    if ((f = fopen("pcs.txt", "w"))) {
        fprintf(f, "# code at %08lx, %lu bytes; offset on the stack %lu; samples %lu inside, %lu outside, %lu waiting, %lu not found, %lu with an odd status\n", code, size, offset, inside, outside, waits, lost, moved);
        for (n = 0; n < DEEP / 2; n++) if (places[n]) fprintf(f, "# place %lu: %lu\n", n * 2, places[n]);
        for (n = 0; n <= size >> 4; n++) if (hits[n] || callers[n]) fprintf(f, "%lx %u %u\n", n << 4, hits[n], callers[n]);
        fclose(f);
    }
    printf("exit code %ld; %lu samples inside, %lu outside, %lu waiting, in pcs.txt\n", rc, inside, outside, waits);
    FreeVec(hits); FreeVec(callers);
    return rc < 0 ? 20 : rc;
}
