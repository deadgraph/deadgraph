import { Injectable } from '@nestjs/common';

// Never injected. Found only by a runtime lookup: moduleRef.get(LookedUpService).
@Injectable()
export class LookedUpService {}
