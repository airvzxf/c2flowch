#include <stdio.h>

int main(void)
{
    int sum = 0;

    for (int i = 0; i < 8; i++) {
        switch (i % 4) {
        case 0:
            continue;
        case 1:
            sum = sum + 1;
        case 2:
            break;
        default:
            sum = sum - 1;
        }
        sum = sum * 2;
    }

    printf("sum = %d\n", sum);
    return 0;
}
