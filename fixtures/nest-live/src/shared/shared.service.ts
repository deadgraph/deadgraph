import { Injectable } from '@nestjs/common';

@Injectable()
export class SharedService {}

// Registered and exported by SharedModule, but no other module injects it.
@Injectable()
export class SharedUnused {}
