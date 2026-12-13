#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--version") == 0) {
        const char *marker = getenv("YABS_TEST_IPERF3_MARKER");
        if (marker) {
            struct stat metadata;
            if (stat(argv[0], &metadata) != 0)
                return 1;
            FILE *record = fopen(marker, "w");
            if (!record)
                return 1;
            fprintf(record, "%s\n%o\n%ld\n", argv[0], metadata.st_mode & 0777, (long)getpid());
            fclose(record);
        }
        if (getenv("YABS_TEST_IPERF3_PAUSE"))
            for (;;)
                pause();
        puts("iperf 3.22.1 (offline test fixture)");
        return 0;
    }
    puts("{\"end\":{\"sum_received\":{\"bits_per_second\":420000000}}}");
    return 0;
}
