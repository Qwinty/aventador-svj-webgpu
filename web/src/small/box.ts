/** Places are unorm16 in this box: steps of 0.08 mm. Same as in small.wgsl. */
export const BOX_LOW = [-1.3, -0.2, -2.6] as const;
export const BOX_SIZE = 5.24;

/** A corner keeps its material in the low seven bits and its part in the nine above. Same as PART_SHIFT in small.wgsl. */
export const PART_SHIFT = 7;
export const MATERIAL_MASK = (1 << PART_SHIFT) - 1;
export const kindOf = (material: number, part: number): number => material | (part << PART_SHIFT);
export const materialOf = (kind: number): number => kind & MATERIAL_MASK;
export const partOf = (kind: number): number => kind >>> PART_SHIFT;
