# Neon Siege Breaker development

- Make fixes in this game. Only use the unmodified official Violet Agent in /Applications and its bundled SDK. Never modify, rebuild or substitute the Agent, simulator, OS image or input handling outside the game.
- Install only the game as `neon-siege-b` through the official app installer. Preserve player data. Test the full game with touch input, including held drags, and keep on-screen controls touch-only.
- Run `python3 -B build.py test -- --include-ignored --nocapture` and `python3 -B build.py phone` before playtesting. Report automated game tests and live Agent checks separately.
- Keep builds local for the owner to play. Get explicit approval before publishing.
