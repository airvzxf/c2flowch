#include <stdio.h>

int first_odd(int x) {
  for (;;) {
    if (x % 2)
      break;
    return 0;
  }
  return x;
}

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
  printf("%d\n", first_odd(x));
}
