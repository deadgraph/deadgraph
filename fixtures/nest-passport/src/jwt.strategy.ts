import { Injectable } from '@nestjs/common';
import { PassportStrategy } from '@nestjs/passport';
import { Strategy } from 'passport-jwt';

// Passport strategies register themselves when constructed: nothing injects them by class.
@Injectable()
export class JwtStrategy extends PassportStrategy(Strategy) {
  validate() {
    return 1;
  }
}
