import { Injectable } from '@nestjs/common';

// Registered only through RootModule.forRoot(...) and never injected.
@Injectable()
export class ForRootDead {}
