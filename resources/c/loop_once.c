#include <stdio.h>

int main() {
  int x = 0;
  for (;;) {
    if (x)
      break;
    x++;
    break;
  }
  while (1) {
    break;
  }
  printf("%d\n", x);
}
