/* Test launcher only. Restrict EXECUTE by inode for the complete child tree,
 * including the activation daemon. No host files, modes or mounts change. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/landlock.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>
static void fail(const char *op) { perror(op); exit(125); }
int main(int argc, char **argv) {
    struct landlock_ruleset_attr rules = {.handled_access_fs = LANDLOCK_ACCESS_FS_EXECUTE};
    int set = syscall(SYS_landlock_create_ruleset, &rules, sizeof(rules), 0);
    if (set < 0) fail("create execute domain");
    int i = 1;
    for (; i < argc && strcmp(argv[i], "--"); i++) {
        int fd = open(argv[i], O_PATH | O_CLOEXEC);
        if (fd < 0) fail(argv[i]);
        struct stat st;
        if (fstat(fd, &st) || !S_ISREG(st.st_mode)) fail("expected executable file");
        struct landlock_path_beneath_attr r = {.allowed_access=LANDLOCK_ACCESS_FS_EXECUTE, .parent_fd=fd};
        if (syscall(SYS_landlock_add_rule, set, LANDLOCK_RULE_PATH_BENEATH, &r, 0)) fail(argv[i]);
        close(fd);
    }
    if (++i >= argc) return 125;
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || syscall(SYS_landlock_restrict_self, set, 0)) fail("restrict child");
    close(set);
    execv(argv[i], &argv[i]);
    int denied = errno == EACCES;
    perror(argv[i]);
    return denied ? 126 : 127;
}
