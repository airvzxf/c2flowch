#include <stdio.h>

int main(void)
{
    int n = 3;

    do {
        printf("plain block\n");
        n = n + 1;
    } while (0);

    do {
        if (n > 5) {
            break;
        }
        n = n * 2;
        if (n > 7) {
            continue;
        }
        printf("n = %d\n", n);
    } while (0);

    return 0;
}
