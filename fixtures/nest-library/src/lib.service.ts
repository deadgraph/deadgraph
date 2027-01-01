import { Injectable } from '@nestjs/common';

@Injectable()
export class LibService {}

// Exported by LibModule, but no module here injects it. A library export is public API,
// so no export issue is reported, while the provider check still applies.
@Injectable()
export class Other {}
