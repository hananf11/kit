// Password check for the Kit lock screen. Usage: pam-auth SERVICE USER, password on stdin (one line).
// Exit 0: authenticated. 1: wrong password or PAM refused. 2: could not run the check.
// The password is never printed or logged and is wiped from memory after use.
//
// pam-devel is not installed on this machine, so the few PAM declarations needed are repeated here.
// They are the stable Linux-PAM ABI (security/_pam_types.h). With the headers present, replace them
// with #include <security/pam_appl.h>.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct pam_message { int msg_style; const char *msg; };
struct pam_response { char *resp; int resp_retcode; };
struct pam_conv {
    int (*conv)(int, const struct pam_message **, struct pam_response **, void *);
    void *appdata_ptr;
};
typedef struct pam_handle pam_handle_t;
extern int pam_start(const char *, const char *, const struct pam_conv *, pam_handle_t **);
extern int pam_authenticate(pam_handle_t *, int);
extern int pam_end(pam_handle_t *, int);

#define PAM_SUCCESS 0
#define PAM_CONV_ERR 19
#define PAM_PROMPT_ECHO_OFF 1
#define PAM_PROMPT_ECHO_ON 2

static char password[1024];

static int converse(int count, const struct pam_message **msgs, struct pam_response **out, void *data) {
    (void)data;
    struct pam_response *replies = calloc((size_t)count, sizeof *replies);
    if (!replies) return PAM_CONV_ERR;
    for (int i = 0; i < count; i++) {
        // Prompts get the password; error and info messages are dropped, since they could echo it.
        if (msgs[i]->msg_style == PAM_PROMPT_ECHO_OFF || msgs[i]->msg_style == PAM_PROMPT_ECHO_ON) {
            replies[i].resp = strdup(password);
            if (!replies[i].resp) {
                for (int j = 0; j < i; j++) free(replies[j].resp);
                free(replies);
                return PAM_CONV_ERR;
            }
        }
    }
    *out = replies;
    return PAM_SUCCESS;
}

int main(int argc, char **argv) {
    if (argc != 3) {
        fputs("usage: pam-auth SERVICE USER < password\n", stderr);
        return 2;
    }
    if (!fgets(password, sizeof password, stdin)) return 2;
    password[strcspn(password, "\r\n")] = 0;
    // Length only, never the content.
    fprintf(stderr, "received %zu characters\n", strlen(password));

    struct pam_conv conv = { converse, NULL };
    pam_handle_t *pamh = NULL;
    if (pam_start(argv[1], argv[2], &conv, &pamh) != PAM_SUCCESS) {
        explicit_bzero(password, sizeof password);
        return 2;
    }
    int rc = pam_authenticate(pamh, 0);
    // Like swaylock, no pam_acct_mgmt: /etc/pam.d/swaylock has no account stack, so it would always fail.
    pam_end(pamh, rc);
    explicit_bzero(password, sizeof password);
    return rc == PAM_SUCCESS ? 0 : 1;
}
