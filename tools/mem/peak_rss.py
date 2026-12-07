import resource
import subprocess
import sys
import time

started = time.time()
done = subprocess.run(sys.argv[1:], capture_output=True, text=True)
peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
peak /= 1 if sys.platform == "darwin" else 1024
print(f"exit {done.returncode}, {time.time() - started:.1f} s, peak resident {peak / 1048576:.1f} MB: {' '.join(sys.argv[2:4])}")
print((done.stdout + done.stderr).strip()[-200:])
