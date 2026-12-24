/** The outline of a square with the soft corners of the icons of iOS. The larger `power` is, the closer to a square. */
export function squircle(x: number, y: number, width: number, height: number, power = 4.2, points = 72): string {
  const along = (value: number) => Math.sign(value) * Math.abs(value) ** (2 / power);
  const line = Array.from({ length: points }, (_, index) => {
    const angle = (index / points) * 2 * Math.PI;
    const column = x + (width / 2) * (1 + along(Math.cos(angle)));
    const row = y + (height / 2) * (1 + along(Math.sin(angle)));
    return `${column.toFixed(2)} ${row.toFixed(2)}`;
  });
  return `M${line.join('L')}Z`;
}
