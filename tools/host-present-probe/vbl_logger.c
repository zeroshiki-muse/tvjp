// Continuous DRM vblank logger: open /dev/dri/card1 as a non-master client
// and record the kernel vblank timestamp for each vblank, alongside the
// local CLOCK_MONOTONIC time. Read-only (no modesetting). Used to correlate
// wp_presentation feedback timestamps with real vblanks.
//
// Build (needs libdrm headers): gcc -I/usr/include/libdrm -o /tmp/vbl_logger vbl_logger.c -ldrm
// Run: ./vbl_logger [count]   (default 1300 ~= 21s at 60Hz)
// Output CSV: idx,seq,kernel_sec,kernel_usec,local_mono_us
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
#include <errno.h>
#include <string.h>
#include <stdlib.h>
#include <time.h>
#include <xf86drm.h>
#include <xf86drmMode.h>

static long long now_us(void) {
    struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long long)ts.tv_sec * 1000000LL + ts.tv_nsec / 1000;
}

int main(int argc, char **argv) {
    int count = argc > 1 ? atoi(argv[1]) : 1300;
    int fd = open("/dev/dri/card1", O_RDWR);
    if (fd < 0) { perror("open /dev/dri/card1"); return 1; }
    printf("csv,idx,seq,kernel_sec,kernel_usec,local_mono_us\n");
    fflush(stdout);
    for (int i = 0; i < count; i++) {
        drmVBlank vbl;
        memset(&vbl, 0, sizeof(vbl));
        vbl.request.type = DRM_VBLANK_RELATIVE;
        vbl.request.sequence = 1;
        int r = drmWaitVBlank(fd, &vbl);
        long long t = now_us();
        if (r != 0) {
            printf("err,%d,%d,%s\n", i, errno, strerror(errno));
        } else {
            printf("csv,%d,%u,%ld,%ld,%lld\n", i, vbl.reply.sequence,
                vbl.reply.tval_sec, vbl.reply.tval_usec, t);
        }
        fflush(stdout);
    }
    close(fd);
    return 0;
}
