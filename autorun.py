import os
import subprocess
import io

program_names = os.listdir("./logo-programs")

for program in program_names:
    if program.startswith("3_"):
        result = subprocess.run(['cargo', 'run', '--', f"./logo-programs\\{program}", '-Awarnings'])