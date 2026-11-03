// pdf_viewer.mjs reads the core library from globalThis.pdfjsLib when it loads,
// so this module must be imported before it.
import * as pdfjsLib from 'pdfjs-dist';

pdfjsLib.GlobalWorkerOptions.workerSrc = './pdfjs/pdf.worker.min.mjs';
globalThis.pdfjsLib = pdfjsLib;

export default pdfjsLib;
