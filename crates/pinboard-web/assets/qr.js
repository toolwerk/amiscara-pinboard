// A code for cameras, from the path the server has worked out.
const SVG = 'http://www.w3.org/2000/svg';

/** Dark on white in every theme, or a camera does not know it. */
export function qr({ size, path }, label) {
  const svg = document.createElementNS(SVG, 'svg'), dots = document.createElementNS(SVG, 'path');
  // Four empty dots around it belong to the code.
  svg.setAttribute('viewBox', `-4 -4 ${size + 8} ${size + 8}`);
  svg.setAttribute('class', 'pb-qr');
  svg.setAttribute('role', 'img');
  svg.setAttribute('aria-label', label);
  dots.setAttribute('d', path);
  svg.append(dots);
  return svg;
}
