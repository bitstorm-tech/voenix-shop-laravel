export interface CropState {
    rx: number; // x-offset as fraction of image width (0–1)
    ry: number; // y-offset as fraction of image height (0–1)
    rw: number; // width as fraction of image width (0–1)
    rh: number; // height as fraction of image height (0–1)
    rotation: number; // rotation in degrees (0, 90, 180, 270)
}

export interface Step {
    number: number;
    label: string;
}
