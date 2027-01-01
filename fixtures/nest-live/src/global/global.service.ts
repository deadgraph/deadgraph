import { Injectable } from '@nestjs/common';

// Exported from a @Global module. Export checks skip global modules, but the provider is still checked.
@Injectable()
export class GlobalUnused {}
